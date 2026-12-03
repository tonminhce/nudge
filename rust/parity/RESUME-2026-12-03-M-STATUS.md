# Batch M state at merge point — what landed, what is still open, who owns it

Recorded on `main@fbb499cc` (2026-12-03, ~11:14 +0700). Everything below is what a command in this
repository produced, not a lane's summary of itself. Reference `127.0.0.1:3001` stayed read-only.
`main` is 15 commits ahead of `origin/main` and NOT pushed: the batch has one canonical gate and its
harness leg is red, so the push waits for that leg.

## 1. Landed in batch M

| commit | what it carries | how it was checked |
| --- | --- | --- |
| `71f51e13` | `feature/differ-fidelity` — tools only (`rust/tools/api-surface-diff.py`) | `git merge-tree` rc=0 |
| `2c4fd56f`, `98ea337b` | `feature/core-workflows` crate slices — #196 AI routing, #154 stub-responder defaults, #160 search-vector seeding, #168 measurement | merge + the batch gate legs |
| `1c74e8d3` | `feature/toolcall-seam` — #203 answerToolCall seam | merge, then re-verified |
| `3c3ed0ee` | `feature/union-configuration` — `UNION_REGISTRY`, `widget_configuration_typename` | merge |
| `6df34308` | `feature/error-code-transport` — error envelope transport | merge |
| `1117d93c` | `feature/rest-app-routes` — 11 reference-declared REST routes + `routes/json_etag.rs` | merge |
| `fb2a1fd4` | `feature/metadata-events` — metadata events through the durable queue | merge |
| `fc96def4` | `feature/events-queue` — #166 consumer namespacing (`queue/consumer.rs`), pushed to origin first | merge |
| `4e906a23`…`4a37d1fb` | dead-code gates, `OutboxRow` type alias (`metadata/api/events.rs`), the double-borrow drop in `metadata/api/service.rs:6529` | `cargo fmt`/`clippy` legs |
| `e578e7f6` | the union leaf rule: `("PageLayoutWidget","configuration","WidgetConfiguration!")` moved from `SCALAR_FIELD_TYPES` (was :3588) into `OBJECT_FIELD_TYPES` (:3033) | `cargo test -p nudge-server --lib -- metadata::api::selection` → 77 passed, 0 failed, 2228 filtered |
| `fbb499cc` | `feature/core-workflows` evidence: `parity/backend/api-surface-diff-2026-12-03-{control,lane}.json` (149,284 / 123,395 bytes) + `-control-ledger.md` / `-lane-ledger.md` + `parity/core-workflows/LANE-186-2026-12-03.md` | byte counts + the 154/68 control row read back from the ledger |

The branch's own `rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` rewrites were deliberately NOT taken:
round 5 regenerates that block and the branch copy predates the batch L artifact on main.

Closed worktrees (branches fully merged, clean trees): `feature/differ-fidelity`,
`feature/error-code-transport`, `feature/rest-app-routes`. `/tmp/nudge-target-error-code-transport`
(25 GiB) removed; volume went 36 GiB → 52 GiB free.

## 2. Gate legs on the merged tree

- `cargo fmt --all --check` → `FMT_RC=0`; `cargo clippy -j 2 --workspace --all-targets -- -D warnings`
  → `CLIPPY_RC=0` (`/tmp/bm-gate3.log`).
- `bash rust/tools/test-workspace.sh` → `HARNESS_RC=101`, `2300 passed; 5 failed`
  (`/tmp/bm-harness3.txt`, failure list at lines 3592-3597). Attribution of those 5:
  - the 3 `metadata::api::selection` union tests — closed by `e578e7f6` (measured: 3 passed, plus the
    whole module at 77/0).
  - `events::outbox::tests::the_relay_hands_a_recovered_metadata_batch_to_the_durable_webhook_queue`
    (outbox.rs:1665) — fails when run ALONE (`/tmp/bm-outbox-alone.txt`): `next_frame` panics at
    outbox.rs:1349-1351 "a frame reaches the subscriber", so the relayed metadata batch reaches neither
    the open event stream nor the durable `DURABLE_METADATA_BATCH_JOB` queue row. Product gap, not test
    gap.
  - `query::entry::graphql::tests::bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
    — passes alone (`/tmp/bm-bulk-alone.txt`), fails only in the full run with
    `graphql.rs:8468 waiting for bulk webhook delivery: Elapsed(())` and
    `graphql.rs:8684 webhook receiver signal: RecvError(())`. Both tests hold `DB_TEST_LOCK`, so the
    claim travels through process-global state: `queue/mod.rs:24 static SHARED_WORKER: OnceLock` pins
    the first installer's pool/worker for the whole test binary, and `queue/consumer.rs:49 namespaced()`
    reads `NUDGE_QUEUE_CONSUMER` once per process, so two tests in one binary cannot get different key
    spaces through it.

## 3. Ownership matrix while the follow-up lanes run

| lane | session | worktree | branch | exclusive files |
| --- | --- | --- | --- | --- |
| queue-relay | `f48be2c5-e5c7-5492-a3a2-c9fc95a59c4f` | `.worktrees/queue-relay` | `feature/queue-relay` (off `e578e7f6`) | `events/outbox.rs`, `queue/**`, `webhook/**`, `consumers.rs`, `metadata/api/events.rs` |
| md-error-envelope | `23ffbe78-f2b8-57f2-a35b-08153ef66eef` | `.worktrees/md-error` | `feature/md-error-envelope` (off `fbb499cc`) | `metadata/api/page_layouts.rs`, `metadata/api/errors.rs`, `metadata/api/selection.rs` |
| auth-flow-pages | `9cf51276-4111-5678-add9-6a56c086e9c0` | `.worktrees/auth-flow-pages` | `feature/auth-flow-pages` | `workflow/**`, `events/{gate,payload,queue_job,registry}.rs`, `front-app/**` |

Nobody else may take those paths until the lanes report. `query/entry/graphql.rs` and
`metadata/api/{handlers,service}.rs` have no lane right now (core-workflows' remaining crate delta is
one line in `service.rs`, already equivalent to `4a37d1fb`).

## 4. Correction to `RESUME-2026-12-03-M.md`

- §2/§3 row 11 described `feature/auth-flow-pages` as "front-end only". Measured on the branch:
  17 crate files, +5,067/−82, including `workflow/pending_wake_up.rs` (+1,244), `workflow/wake.rs`
  (+614), `workflow/queue.rs` (+300) — it also already merged `feature/wf-actions` (170b7726) and
  `feature/events-queue` (e966fceb). So it carries #208, #220 and #222, and `feature/wf-actions` is a
  supersedable salvage branch, not a separate merge step.
- The merge check for it is red: `cc12b3dd` (scratch worktree `.worktrees/mcheck`, log
  `/tmp/bm-mcheck.txt`, `CHECK_RC=101`) fails at `workflow/dispatcher.rs:480` and `:549`
  (missing `awaited_step_output` in the `WorkflowRunJobData` initializers, the field `queue.rs:121-138`
  added), `workflow/actions/exec.rs:1173` (`i64::try_from(f64)`), plus an unused `Duration` import and
  unused `workspace_id`/`object_metadata` bindings that `clippy -D warnings` rejects. Coordinates sent
  back to the lane.
- §2 row for `feature/app-billing`: landed after a hand resolve, not excluded. The conflicts came from
  the `3c848de8` revert deleting `app_billing/` while leaving the flattened
  `routes/discovery/billing.rs` mount, so both mounts had to be reconciled by hand (one module
  declaration in `lib.rs`, one `merge(app_billing::routes())`, the flattened file removed). Scratch
  legs on the merged tree: `FMT_RC=0`, `CHECK_RC=0`. Ledger rows and the ten remaining divergences are
  in the `/app/billing (task #204)` section of `rust/FEATURE-PARITY.md`; merge commit `2af7a22b`,
  ledger commit `e5703cde`. §4's prediction table stays un-scored until round 5 re-measures this tree.

## 5. Rows still without an owner after batch M lands

- 4 `rest`/`route-missing`: `/file`, `/rest/ai/generate-text`, `/rest/open-api/core`,
  `/rest/open-api/metadata` (the `rest-app-routes` set covers the other 11).
- 37 `rest`/`route-extra`, 6 `core/*/op-extra`, 1 `port/metadata`/`introspection` — product decisions.
- `extra-op:search` still needs a live acceptance probe before it can be read as port-only surface:
  reference core introspection hides the root while a live `{ search }` validates as
  `SearchResultConnection!`.
- #216 two-sided app-behavior captures (modal, toast, side panel, drag, focus) — no lane yet.

## 6. Gate host for the batch M canonical run

The batch gate runs in `.worktrees/mcheck` (branch `tmp/abilling`, fast-forwarded to `main` at
`57c7ef00`) with `CARGO_TARGET_DIR=/tmp/nudge-target-mcheck`, not in the primary checkout and not in a
fresh `/tmp/nudge-target-mbatch`. Reason: that target dir already carries the merged app-billing tree
compiled with `FMT_RC=0` / `CHECK_RC=0`, and the harness compiles the TEST target, so a cold dir costs
the whole workspace build again while four lanes are already competing for two cargo slots. The
worktree stays until the gate is stamped — deleting it would bake a dead `CARGO_MANIFEST_DIR` into the
test binaries it built, which is a known red-gate source.

Before the gate: merge each lane whose callback reports green legs, then
`bash rust/tools/test-workspace.sh` with `NUDGE_TEST_DATABASE_URL` and
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` exported, and pre-flight postgres `:5444` plus
redis `:6379`/`:6380`. Push only after the `HARNESS_RC=0` marker is in the log; `origin/main` is
currently 77 commits behind.

Lanes live at the time of writing: queue-relay `f48be2c5-…` (#151/#152/#166), md-error-envelope
`23ffbe78-…` (16 error rows + `commandMenuItems`), auth-flow `9cf51276-…` (compile fix, #208/#220/#222),
billing-divergences `41bd05e8-…` (#226).

## 7. Pre-merge audit of the live branch tips (measured 2026-12-03 ~04:32Z, main `b2e2377e`)

| branch | commits ahead of main | file delta | `git merge-tree` vs main | worktree |
| --- | --- | --- | --- | --- |
| `feature/queue-relay` | 1 (`3b39b328`) | 5 files +198/−12 | clean | 0 modified |
| `feature/md-error-envelope` | 0 | — | clean | 6 modified |
| `feature/auth-flow-pages` | 15 | 67 files +63537/−969 | clean | 6 modified |
| `feature/billing-divergences` | 0 | — | clean | 2 modified |
| `feature/core-workflows` | 5 (`cf8a29fd`) | 8 files +7560/−187 | **CONFLICT in `rust/FEATURE-PARITY.md` only** | 7 modified |

Two branches sit at `ahead=0` with a dirty worktree, so their work is uncommitted rather than landed —
nothing to merge from them yet.

The single `route-missing`-style hazard is the shared ledger. `feature/core-workflows` removes 142 lines
from `rust/FEATURE-PARITY.md` relative to the merge base `3634710b`, and the removal is exactly two
sections — `## coreWorkflows root family on the core plane` and `## Union project() pruning — handoff
status` — i.e. the lane's own prose, moved out of the shared files on purpose (commit `88cec821`). It is
not the batch-E pattern where a branch carried a truncated ledger as collateral damage. The replacement
lives in `rust/parity/core-workflows/LANE-186-2026-12-03.md` (247 lines), whose `## Ledger rows to apply
at merge` section numbers six edits to `FEATURE-PARITY.md` (AI roots table ~`:2282`, the 20-stub-route row
~`:2585`, the `currentUser` row ~`:3679`, the two moved sections) and one to `UI_PARITY.md` (the open-set
paragraph for #196/#154/#160/#168).

Merge recipe therefore: resolve both shared files by taking **main's** copy, then apply the six numbered
rows from the lane report by hand, keeping the lane's wording. Do not accept the branch version of either
parity file — it predates the `9d9ff7b2` / `b2e2377e` / app-billing sections that only exist on main.

Two premises this audit changes, for the record:
- #220 was titled "wire the *unmounted* WAIT/wake-up pipeline". On `feature/auth-flow-pages` the modules
  are declared (`rust/crates/server/src/workflow/mod.rs:9` `pub mod pending_wake_up;`, `:15` `pub mod wake;`)
  and called (`rust/crates/server/src/workflow/executor.rs:144` `wake::cancel_run_waits`, `:205`
  `wake::arm_step_wait`, `:223` `pending_wake_up::cancel_step_waits`), so the mounting half is done in the
  branch. Whether a consumer drives `find_overdue_wake_ups` is #222 and is the lane's to report.
- The 63k-line insertions on `feature/auth-flow-pages` are parity captures under
  `rust/parity/auth-flow/**/port.json` (largest: `reset-password-token/port.json` 14742), not vendored
  build output. Real source there is `auth_pages/steps.rs` (+1516), `workflow/pending_wake_up.rs` (+1244),
  `assets/auth-pages.css` (+660), `workflow/wake.rs` (+614), `auth_pages.rs` (+416/−…).
