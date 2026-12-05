# Objective completion audit — Twenty CRM 2.61.0 → Nudge (Rust)

Audit date: 2026-12-02 (final revision of the 2026-12-01/02 wave). `origin/main` = `e09a9a5a`, closing gate GREEN: fmt 0, clippy 0, harness 1554/0, front-app 323/0. The credential probe now scores **80 / 80** on both bases and the `User` field probe **40 / 40**.
rows are listed at the end with the lane that owns each one.

## Re-stated 2026-12-05 after the batch AY publish — `origin/main` = `adf718e4`

**The objective is NOT achieved.** Batch AY is published: the `feature/front-ui` fold (`5acc3433` -> `e0a2a0c2`,
73 files, 3 `.rs`) plus the CI fix `7ee834ef` (the workspace-cache db_test moved into the module CI skips and got
a real CI leg). Its canonical gate is green — `FMT_RC=0`, `CLIPPY_RC=0` with a real `Checking nudge-server` line,
the three wasm legs 0, `HARNESS_RC=0`, `HARNESS_RESULT_LINES=11` (3545 passed / 0 failed),
`HARNESS_DB_STATE=reachable`, `HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE` — and the
ledger was re-measured on that same tree with the tracked instrument (`BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`,
`MEASURE_RC=0`, run label `2026-12-05-7ee834ef-seeded`): **36 rows / 36 groups / 0 measurement gaps**, i.e. the
prediction recorded before the measurement was confirmed exactly.

| family | rows | owner (live) | what closes it |
| --- | --- | --- | --- |
| route-extra | 29 | auth-transport | the capability must be reachable on the reference's GraphQL auth roots BEFORE the REST registration is dropped; the port's REST handler also issues/clears a session cookie, which the metadata plane cannot do |
| op-extra | 6 | meta-converge (5), core-introspection (1) | the reference declares no counterpart for these port-only roots; `abortFileUpload` is the one core-plane root and its removal also touches `front-core/src/file_upload.rs` |
| introspection | 1 | meta-converge | the /metadata plane rejects `__schema`/`__type` while the reference answers them for an authenticated caller |

**What is still not ledgered at all** (measured on the published tree, not inferred): `rust/UI_PARITY.md` has ZERO
`GENERATED ui-parity-diff` markers, so the UI tier's measured divergences have no published ledger; and in
`rust/FEATURE-PARITY.md` the animation/interaction tier is nearly absent (`animation` 2 mentions, `transition` 1,
`easing` 0, `hover` 0, `modal` 0, `shortcut` 0, `skeleton` 1, `focus` 3) while the backend tiers are heavily
represented (`workflow` 301, `agent` 163, `MCP` 108, `icon` 24). The evidence for those tiers EXISTS
(`rust/parity/ui/` 312 files with `animation-browser-checklist-2.61.0.md`, `animation-inventory-2.61.0.md`,
`animations-{reference,port-before-control,port-after-fixes}-2026-12-01.json`, `anim-residuals-port3-2026-12-01.json`;
`rust/parity/icons/` 25 files with the colour and state audits; `rust/parity/overlays/` 72 files with
`overlay-motion-transition-diff.json` and the release frame times; instruments `rust/tools/capture-motion-tokens.mjs`,
`capture-icon-states.mjs`, `capture-icon-colors.mjs`) but it is dated 2026-12-01 and was never turned into rows.
**Next dispatch when a lane slot frees:** re-measure the animation + icon + interaction tiers against the live
reference on the current tree and deliver a `GENERATED motion-parity-diff` block with one row per divergence
carrying the port file:line, the measured duration and easing, and the reference's value.

**Measurement-integrity rule that now applies to every tier** (learned from the UI tier's first delivery): a
per-scenario count proves nothing until the scenario is proven DISTINCT. Checksumming the UI capture showed
`welcome-nudge.png` and `signin-nudge.png` byte-identical and the DOM hashes of welcome/signin/password/toast
all equal on both sides — three scenarios had captured the welcome page, and the `toast | 0 | measured equal` row
would have published as "the toast surface matches the reference". So: record the origin URL, the resulting route,
a DOM fingerprint and the screenshot sha256 per capture; a fingerprint that equals another scenario's is a FAILED
scenario -> unmeasured, never a pass; a zero count is a pass only for a surface proven distinct.

**Environment facts for the next lane** (they cost an hour this cycle): the parity database `nudge_ui_parity`'s
signing key belongs to the secret in `/tmp/nudge-server-ui-parity.env` (fingerprint `82e2b213`); a server booted
against it with any other secret re-creates the key with an id the ledger instrument cannot adopt, and the
instrument then fails with `ENV_APP_SECRET_MISMATCH` — a message that names the wrong cause (the real state was
"no key row"). Boot with that env file and take `PG_DATABASE_URL`/`REDIS_URL` from `nudge_pg_url nudge_ui_parity`
and `nudge_redis_url_live`; the file's own values point at the dead Homebrew `:5444` Postgres and the dead `:6380`
Redis. The ledger identity `ledger@local.test` (from `/tmp/nudge-ledger-creds.json`) owns workspace
`2fa2200d-b39d-4e7e-886a-c38295317691`; the port's `POST /auth/sign-up` answers 201 with
`accessToken, refreshToken, user, workspace, workspaceId`.

## Re-stated 2026-12-04 after the batch AN publish

`origin/main` = `89a2ea82`; batches AA through AN are published (fourteen batches, every one with
`GATE_DONE` and `HARNESS_RC=0`: 3436, 3439, 3439, 3440, 3440, 3440, 3447, 3450, 3455, 3472, 3478
passed / 0 failed in the harness leg, each with its verdict and logs under
`rust/parity/batch-<x>/gate-2026-12-04-round1/`). **The objective is NOT achieved.** The measured
ledger is now **50 rows / 45 groups / 0 measurement gaps** (it was 69 / 53 / 6 after batch AA):

| family | rows | owner | note |
| --- | --- | --- | --- |
| route-extra | 35 | auth-transport (routes) + meta-converge (roots) | the port's REST /auth routes the reference does not have; the reference declares NO REST auth route at all (404), its 401 lives only in GraphQL `extensions`, and only 8 of the port's 35 auth GraphQL roots were real - the rest were `STUB_ROOTS`. Closing them needs the roots real first, which needs a visibility grant on the private auth functions (in flight) and then the frontend moved and the registrations dropped |
| error-contentType | 6 | meta-converge | the reference has TWO raw writers (bare for a rejected credential, charset for a validation error); the seam now marks the credential rejection bare (3 rows closed) - the 5 remaining core-plane validation rows and `missing-token:metadata` need the core writer measured |
| op-extra | 6 | meta-converge (5) + core-introspection (1) | port-only roots; `abortFileUpload` is a deliberate KEEP decided by census (ref core 418 roots / 0 upload names vs port 410 / 3, flip rc 101) |
| framing | 2 | rest-dispatch (1) + meta-converge (1) | `POST /rest/ai/generate-text` reference 403 vs port 400 (the guard must precede the body validation); `POST /metadata` reference 400 vs port 200 |
| introspection | 1 | meta-converge | the metadata plane rejects `__schema`/`__type`; the core plane serves them |

Closed in this cycle with two-sided evidence: the `type-missing` family (32 rows - the reference's
32 core filter types are now declared through one `CORE_FILTER_SHAPES` table), `error-hasLocations`
(6 rows), the credential-rejection content types (3 rows), the last `route-missing` row, both
`route-extra` invite-hash rows, and #202 (the record-index Filter CTA is now the reference's floating
popover, with the DOM + pixel pair under `rust/parity/ui-parity-2026-12-04/`). #209/#210 closed as
parity after the lane corrected the premise (the reference has no NUMERIC/POSITION/TS_VECTOR cell and
its RATING cell is the 5-star slider the port already renders).

Instrument changes that made the ledger truthful: the core-plane TYPE-NAME leg (the reference's
undeclared types are now rows), the deterministic expired-token probe (the aged token is retained as
fuel, so the expiry case is measured on every run instead of alternating), the coverage leg now
counting an unpublished type as a miss instead of skipping it (metadata dtoTypes 357/409 = 87.3%,
dtoFields 3802/4562 = 83.3%; core 534/534 and 15226/15226), and the parity token tools signing in
over the GraphQL roots instead of the REST /auth routes.

Frontend tier, still the least measured part of the objective: the ui-parity lane owns the empty
states, the sort UI, the keyboard shortcuts (including the reference's `shift+/` Keyboard-shortcuts
dialog, which the port does not have), the ArrowDown visual row focus, the side panel as a ROUTE,
#221 (the record-row drag - the port's helpers were cut from main because nothing called them), the
animation/interaction states, and the four cell types; the chat-surface lane owns the #201 pair (its
reference half is published, its port half and the run-queueing behaviour pair are in flight); the
mcp-tool lane owns #159, the last unexecuted workflow action type (MCP_TOOL execution semantics).

## Re-stated 2026-12-04 after the batch AA-AI publishes

`origin/main` = `4f812476`; batches AA, AB, AC, AD, AE, AF, AG and AH are published, batch AI (the
ui-parity Filter CTA popover) is in its gate. **The objective is NOT achieved.** What changed in this
cycle, measured:

- The ledger is now TRUTHFUL. The differ gained a core-plane TYPE-NAME leg, so the reference's core
  types are compared against the port's published schema instead of being invisible: **89 rows / 49
  groups / 0 measurement gaps** (route-extra 35, type-missing 32, error-contentType 8,
  error-hasLocations 6, op-extra 6, framing 1, introspection 1). Before this cycle the same tree read
  61 rows / 47 groups / 2 gaps; the growth is the blind spot becoming visible (34 reference types the
  port never declared became measured rows), NOT a regression. The two `deprecation-unmeasurable`
  markers are gone because the type rows now file them.
- The #219 expired-token probe is deterministic: the aged reference token is RETAINED in the chronicle
  as the probe's fuel instead of being spent, so the expiry case is measured on every run instead of
  alternating between measured and unproven (the ledger used to read 61/47/2 on one run and 62/49/4 on
  the next). `error-envelope` is 0 and the eight `error-contentType` rows are stable, including the
  newly visible `expired-token:metadata/contentType`.
- The parity token tools no longer call the REST auth routes: `mint-port-token.py`,
  `nudge-token.py`, `seed-parity-fixture.py` and the differ's error battery sign in with the `signIn`
  mutation and exchange with `getAuthTokensFromLoginToken` on `/metadata` (verified live: a 590-char
  token, `/auth/me` answering 200 with it, the differ selftest rc 0). Three route-extra rows that were
  blocked on the instrument itself are unblocked.
- #202 is CLOSED two-sided (lane `ui-parity`, tip `84795eee`): the record-index Filter CTA is the
  reference's floating popover (322px at bottom-end +8px, the glass surface, the 2px close icon, the
  search-field focus entry, and the reference's NO fade on open), with 5 pins and 4 flips (rc 101 each,
  restore rc 0) and DOM+pixel pairs under `rust/parity/ui-parity-2026-12-04/`.
- #209/#210's premise was CORRECTED by the ui-parity census: the reference renders NO RATING cell at
  all (0), and NUMERIC/POSITION/TS_VECTOR are one-sided `isSystem` metadata rows - so the port does
  not need a RATING renderer to match, and the row that matters is whether the port renders those
  `isSystem` cells the way the reference does.
- The missing-credential contract is PLANE-SCOPED (lane `auth-transport`): the reference answers 403
  FORBIDDEN_EXCEPTION on guarded REST and 404 on `/auth/**` (it has no such routes), and 401 lives only
  in the GraphQL `extensions` envelope, so `AuthError::missing_credential(path)` renames only `/auth/**`
  to 401. `auth-e2e.sh` went 332/50 -> 379/4 with no expectation edited.
- The core plane's #310 half landed (lane `core-introspection`, tip `332b690d`): RichTextFilterInput
  and StringFilter are declared, closing 2 of the 34 type-missing rows and 2 of the 3 framing rows, and
  the #290 operator contract is measured two-sided (the reference's allowed operators per field type,
  the writers at `query/filter/model.rs:188/:191`).
- The batch AH gate was RED at the clippy leg on three lints the lane's own clippy did not deny (it ran
  without `-D warnings`): two `op_ref` and one `result_large_err` in the lane's new code. They were
  fixed mechanically (values compared directly, the form-body refusal response boxed) and the gate
  re-ran green (3450 passed / 0 failed).

Requirement-by-requirement deltas since the 2026-12-03 statement: req 1 (animation) stays PARTIAL -
the ui-parity lane now owns the remaining transitions for the views it owns; req 3 (backend) stays
PARTIAL with the numbers above and the live owners: `type-missing` 32 -> lane `core-introspection`,
`route-extra` 35 -> lane `auth-transport` (blocked on the stub metadata roots lane `meta-converge`
owns), `error-contentType` 8 + `error-hasLocations` 6 + `op-extra` 6 + `introspection` 1 -> lane
`meta-converge`; req 4 (frontend) stays PARTIAL with #202 closed and the empty-state, sort-UI,
keyboard-shortcut and animation legs with lane `ui-parity`; req 6 (behaviours) stays PARTIAL with the
side-panel-as-a-route divergence recorded by `ui-parity` and the drag row (#221) still open; reqs 2, 7
and 8 stay CLOSED. The canonical gate for this cycle: batch AH green on `d751cff0` (fmt 0, clippy 0,
three wasm32 clippy legs 0, `HARNESS_RC=0` with 3450 passed / 0 failed) - evidence under
`rust/parity/batch-ah/gate-2026-12-04-round1/`.

## Re-stated 2026-12-03 after the batch L merges

The rows below still carry batch-K shas; this section is the current measurement, and the
stale clauses inside the rows were corrected in place. `origin/main` = `56da1ffe`; `main` is
ahead of it and is not pushed until this batch's canonical harness leg reports its marker.
Three claims in the table were wrong against the tree and are fixed: the cell-renderer
coverage gap (#209) is closed, the shell-cluster row is landed, and the differ's GET-only
route/root legs (#187) are landed.

Every row below names the artifact that proves (or fails to prove) the requirement. A row is
CLOSED only when a live capture or a passing gate backs it — never on the strength of a
prose claim.

## Quality gates (the objective's precondition for claiming completion)

| Gate | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 on the final batch K tree `67a2b6ed`/`7a32c708` (2026-12-03, run from `<repo>/rust`) | `/tmp/bk3-fmt.txt`, `FMT_RC=0` |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | 0 on the batch K Rust (`59ab276e`) | `/tmp/bk2-clippy.txt` — log shows `Checking` nudge-server, nudge-front-ui, nudge-front-app then `Finished in 1m 08s`, `CLIPPY_RC=0`. Reuse is legitimate because `git diff --stat 59ab276e..HEAD -- '*.rs'` is empty — the three commits after it carry no Rust |
| canonical harness `rust/tools/test-workspace.sh` | 0 — **2,949 passed / 0 failed**, no `failures:` line anywhere, biggest leg 2,214 passed in 258.81s, DB legs included | `/tmp/bk2-harness.txt`, judged from the `HARNESS_RC=0` marker written into the log by the runner, not from the wrapper's exit code |
| push to main | **DONE** as a fast-forward: `origin/main` `53e6cf00` → `7a32c708` → `c0c7ea42` (31 commits; `git merge-base --is-ancestor origin/main main` was true before the push; `git rev-list --count origin/main..main` = 0 after) | the stamp is `rust/UI_PARITY.md:8717` ("Batch K gate verdict") |

Earlier gate rows in this file predate batches J–K and their `origin/main` sha (`9691718`) is stale; the
batch-by-batch verdicts are in `rust/UI_PARITY.md` ("Batch G/H/I/K gate verdict" sections at `:8062`,
`:8128`, `:8647`, `:8717`) and the live lane/gate state is `rust/parity/RESUME-2026-12-03.md`.

## Requirement-by-requirement

| # | Objective requirement | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Every animation/transition: enter/exit, hover, focus, active, loading, skeleton, view/table transitions, dialog/popover/menu motion, durations and easings | PARTIAL | `parity/ui/animations-token-inventory-2026-12-01.md` (the app uses Twenty's duration tokens .075/.15/.3/1.5; the "0.14–0.2s cluster" and "53 missing keyframes" were CORRECTED as twenty-website artifacts), `parity/ui/animation-browser-checklist-2.61.0.md` (49 rows), residuals closed by `f39a48a`/`08b6944` (5 CSS + the `main.rs` assertion together). The authenticated two-sided overlay capture exists (and the flagged motion deltas were corrected as capture mis-grabs — see the open-rows table) (`parity/overlays/u1auth-port.json` vs `u1auth-reference.json`) and the remaining motion deltas are MEASURED: `menu-options` and `popover-sort` still transition at `0s ease` on the port while the reference uses `0.15s ease-out`; `popover-filter.surface` uses `0.1s ease` where the reference uses `0s ease`; the port capture is missing the `dialog-add-column`, `dialog-aggregate` and `menu-column-header` surfaces the reference captured. Matching surfaces (`menu-workspace` 0.15s ease-out, `panel-command-menu` 0.3s ease, `panel-record-search` 0.15s ease-out, `panel-side-panel` 0.3s ease) are already equal | UI_PARITY.md "U1" Remaining | partially closed; the measured deltas are the next worklist |
| 2 | Every icon fully ported incl. colours and behavioural states | CLOSED | `parity/icons/icon-states-audit-2026-12-01.md` (22-row per-icon table: default colour + hover/active/disabled/focus) produced by a live CDP sweep against the authenticated reference with dispatched mouse/keyboard; `parity/icons/` holds 25 artifacts; the mapping is pinned by a unit test (`icon-states` lane `ee4057c`). |
| 3 | Complete backend surface: endpoints, GraphQL ops, error contract, permission rules, migrations, webhook, workflow, event behaviour | PARTIAL | `parity/backend/` (23 artifacts) + `parity/backend-surface-audit-2026-11-30.md`; 12 root ops shape parity (1581→0 deltas on objects); error-contract matrix measured live (variable coercion → 400 `BAD_USER_INPUT`, literal/field/unknown-arg → 200 `GRAPHQL_VALIDATION_FAILED`, validation before auth); the credential-wording probe now scores **69/80** (`parity/backend/auth-port-probe-2026-12-01-final.json`) and the 11 rows left are ORDERING cases, not wording; `Role.workspaceMembers` now serves the reference's workspaceMember id space plus `userEmail`/`userId`/`name`/`avatarUrl` with the reference's empty-string convention (`rust/parity/settings/leaf/roles-members-contract-2026-12-01.json`, live-verified); the export subscription now parses its bearer with the shared scheme extractor (case-insensitive, trimmed). **The surface is now measured, not estimated**: `rust/tools/api-surface-diff.py` compares the port against the live reference over `/metadata`, core `/graphql` and the REST routes — core `/graphql` operations **520/534 (97.4 %)**, arguments **1262/1262 (100 %)**, DTO fields **13903/14949 (93.0 %)**, DTO types **520/520 (100 %)**; `/metadata` operations **128/477 (26.8 %)**, arguments **79/133 (59.4 %)**, DTO fields and types **100 %**; **1118** divergence rows in 271 groups (re-measured after the aggregates, orderBy, currentWorkspace and agent-domain merges; the whole API surface is **92.3 %** of the reference's items), every group carrying a port-side file:line (`rust/parity/backend/api-surface-diff-2026-12-02-ledger.md`, `api-surface-diff-2026-12-02.json`); the 40-case error battery differs in 22 cases. Open (re-stated 2026-12-03; the previous tail of this row listed items that are now closed — the chart transport closed with lane `986558f8` and the `User` preference shape with `ab0676fa`): ledger re-measured with `rust/tools/api-surface-diff.py` at **163 divergence rows in 66 groups** on tree `da1faacb` (down from 412/136; `rust/parity/backend/api-surface-diff-*.json`), **not yet re-baselined after batch K** — batch K landed the AI runtime roots (`ai/**` via `b50ad379`), the `coreWorkflows` root family (`workflow/core_list.rs`, merge `64110048`) and the durable queue/webhook-namespacing layer (merge `039846b7`), so the current backend numbers on the table are a floor from before those merges. Open rows on this requirement: eight AI mutations still answer the `/metadata` stub shape instead of the real resolvers (#196, lane `eecb1bca`); thirteen stub-responder roots whose declared defaults never take effect plus the `/rest` DTO key and `workspaceId` gaps (#154/#168, same lane); the `answerToolCall` core-plane registration seam (#203, lane `e928138d`); nine of 23 workflow action types unported with only DATABASE_EVENT able to open a run (#159, lane `03d4837f`); the skill metadata plane whose module is still untracked on `feature/skill-plane` (#199); the expired-token error envelope rows on both planes (#185/#188); `/app/billing` (#204); the differ's route/root legs are NO LONGER GET-only — the behaviour-based legs landed at
`56da1ffe` (+162/-30 in `rust/tools/api-surface-diff.py`) and the re-baseline is
`rust/parity/backend/api-surface-diff-2026-12-03-batchK-round3-ledger.md` at 73 rows / 46
groups, measured on that tree (so it is a batch-K number, not a batch-L one); and the
differ's core leg now reads `const CORE_ROOT_FIELDS`
(`rust/crates/server/src/query/entry/graphql.rs:3573`) against the published `field_entry`
set, which is what finally makes `coreWorkflows` measurable — instrument landed at
`ef2dcd36`, pinned in `fidelity_selftest()`, live row still owed by the batch-L re-measure
(#218). |
| 4 | Complete frontend surface: pages, panels, settings screens, empty states, cell renderers, filter/sort UI, keyboard shortcuts, focus flow | PARTIAL | `rust/UI_PARITY.md` units U1–U5 + Shell each carry "Status: IMPLEMENTED" plus their named remainders; settings leaves cover all 12 sections (Members/Roles/Invite/Developers/Experience/Profile/Calendar/Data model/Layout/Apps/AI/Communication) with per-leaf node-pair diffs (`parity/settings/leaf/leaf-diff.md`); two-sided captures now exist for the Layout and AI leaves (`parity/settings/server-data/base-settings-{layout,ai}.json` + `.png` + `-wire.json`): the Layout leaf pairs 17/17 leaves, the AI leaf 99 reference vs 51 port leaves (the missing integrations block is a tracked row below); `parity/ui/hotkey-parity-table-2026-11-30.md` carries 112 shortcut rows; `parity/ui/empty-state-audit-2026-11-30.md`; `parity/ui/animation-browser-checklist-2.61.0.md` 49 rows; the authenticated cache-refresh + metadata-event E2E is closed with a two-sided measurement (`parity/reference-cache-cadence-evidence.json` + `tools/verify-metadata-cache-e2e.mjs`); overlays behaviour exercised in `parity/overlays/browser-evidence.json` (which also pins the reference commit, the candidate base commit and the candidate source diff sha256). Open (re-stated 2026-12-03, concrete rather than "the next section"): the 12 auth/onboarding `StubPage` routes (#208, lane `9cf51276` — route arms at `front-app/src/app.rs:284-293,302,311`, the table at `UI_PARITY.md:95-130`) and, behind that lane's `app.rs` ownership, the 8 product stub surfaces `/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`, `/home`, `/page/:id`; the cell-renderer coverage gap is CLOSED by the batch L merge (`4508bd05`): the display
renderer now answers `RATING` at `front-core/src/record_fields.rs:475` with the star count
pinned by `RATING_MAX` (:414) and the `RATING_n` token parse (:430-:436), and `NUMERIC |
POSITION | TS_VECTOR` share the arm at :484, with per-type tests at :1393, :1474, :1498 and
:1382. What is still one-sided is the census artifact itself, not the code; the Filter CTA that still renders as an inline bar where the reference opens a floating
popover — measured open on main: the CTA label at `front-app/src/record_index.rs:1234`, the
inline rule rows at :375-:474, and no popover-anchoring primitive anywhere in `front-ui` or
`front-app` (grep for `anchor_rect`/`position_popover` returns nothing) (#202); the `WidgetConfiguration` union leaf rule and client query (#207); the AI leaf still 99 reference vs 51 port leaves; drag interactions in the record index (requirement 6); the workspace-shell cluster (#193), which IS now on `main`: `feature/shell-cluster@8c92d847`
is an ancestor of main (`git merge-base --is-ancestor` true), so the not-found page, the
wordmark overlap and the header band are landed rather than pending; the record-drag slice
was the opposite and was CUT out of main at `4255a549` because nothing called it, which is
#221 and why no drag parity may be claimed for this tree. |
| 5 | Every detail: placeholder copy, empty states, tooltips, counts, formatting, page titles, favicons, scroll/cursor behaviour, token values | PARTIAL | `parity/ui/welcome-plane-alignment-2026-12-01.md`, `parity/dm-mono-font/EVIDENCE.md` (AI code-token box 14→16 px, vendored bytes with sha256), settings copy + 404 copy matched to the reference, page title/favicon work merged earlier. Open: the remaining avatar-tile node pair and the dashboard placeholder slug. |
| 6 | App behaviours: modals, toasts, side panels, command menu, drag interactions, keyboard shortcuts, cursor/focus flow | PARTIAL | `parity/overlays/browser-evidence.json` (focus trap/return, Escape/backdrop/outside dismissal, enter/exit opacity, inert cleanup, typeahead, Modal-over-Popover stacking, Tabs indicator), `parity/ui/command-menu-evidence.json` (Cmd-K, `/`, ARIA active descendant, stacking, focus return, overflow restoration), routed side panel with deep links + Escape restoration. Open: drag interactions in the record index. |
| 7 | Method: every item measured against the live reference, artifacts under `rust/parity/`, divergences recorded with file:line, no parity claim without a capture | CLOSED | 533+ artifacts under `rust/parity/` (ui 266, settings 99, dashboards 39, icons 25, reference 21, kanban 17, backend 17, performance 15, drawer 11, overlays 9, dm-mono-font 4, tools 2, auth 2, record-show 1, people-index 1); `rust/UI_PARITY.md` is the open-task ledger with file:line for every divergence; the reference container was never written to. |
| 8 | Batch discipline: one fmt/clippy/harness gate per batch, commit + push verified progress | CLOSED | every batch in this run: merge → fmt → clippy → harness → push only when all three exits are 0 (`rust/tools/test-workspace.sh`, DB 5433 + redis 6380); `origin/main` = `56da1ffe`; the batch L tree is gated here (fmt leg 0, clippy leg 0 after the
`4255a549` dead-code cut and the `explicit_auto_deref` fix at `record_index.rs:5571`, harness
leg judged from the `HARNESS_RC=` marker in `/tmp/batchL-harness2.log`) and pushed only on a
green marker. |
| 9 | Frontend/backend performance and multithreading, measured not guessed | PARTIAL | `parity/performance/` (15 artifacts) + `rust/UI_PARITY.md` "Record-query performance (2026-12-01)". Measured on a 2001-person / 200-company / 19-bucket dataset: aggregate query p50 **9.28 → 4.49 ms**, p95 **14.21 → 5.65 ms**, 8-request throughput **198 → 323 rps**, 8-way concurrent p95 **52.12 → 37.37 ms** after the cached per-workspace runner blueprint (`cache-before-after-2026-12-01.json`); grid initial load at 1× CPU throttle 14 requests / first data row 520 ms, at 6× throttle 700 ms with the skeleton reappearing once before the fix and not after (`grid-people-port-t{1,6}-{before,after}.json`); query cold first wave and worker-thread spread recorded in `query-port-cold-first-wave.json` and `worker-thread-spread-2026-12-01.json`. Open: the release-frame-time measurement of the overlay animations. |

## Open rows (the objective is not achieved until each one is closed with a capture)

| Row | Where | Owner |
| --- | --- | --- |
| Authenticated side-by-side visual diff of the record index — the measurement tooling now exists on main, and a FRESH capture of the merged main build against the lane's reference capture (`parity/people-index/nudge-people-main-2026-12-02.json` + `diff-main-vs-reference-2026-12-02.json`) measures **427 deltas** (style 340, aria 37, structure 34, geometry 8, text 5, port-missing 2) with the grid rendering 58 nodes live - the same order as the lane's own 431 on its private database (the two runs use different workspaces, so the column sets differ) (`rust/tools/capture-record-index.mjs`, `rust/tools/diff-record-index.mjs`, `rust/tools/_rvd-outline.mjs`, `rust/tools/_rvd-probe.mjs`); the lane fixed the Add-new row geometry (`40px + Name track`, label at x=260 vs the reference 261), the sortless-view ordering by position, the aggregate-menu click no longer toggling the cell, and the focus restore surviving an aggregate submenu swap (merged `930be39b`: `6dca500d`, `3a6d91ae`, `3a0dfbd3`, `513c10a1`) | `rust/parity/people-index/`, `rust/parity/record-show/` | lane `8fbd6fc1` (record-visual-diff) |
| Avatar-tile node pair, sticky header row, aggregate dropdown on the grid — the aggregate dropdown is addressed (`3a0dfbd3` keeps the menu click from toggling the cell, `513c10a1` survives the focus restore when the submenu swaps) and the avatar tile pair was resolved earlier. The "sticky header row" was a STALE PREMISE and is CORRECTED, not worked: the reference renders ONE header per column and carries the upstream band on it (there is no separate sticky header row to port — UI_PARITY.md ≈ line 3091, `RecordBoard.tsx:57` renders the band above the columns) | UI_PARITY.md kanban/records sections | corrected |
| "Add New" row at the bottom of the grid — landed by lane `8fbd6fc1` (`6dca500d`: the row geometry is `40px + Name track` so the label lands at x=260 against the reference 261, and the row width matches) | UI_PARITY.md ≈ line 732 | lane `8fbd6fc1` (record-visual-diff) |
| Record-index drag interactions — REOPENED, and the earlier "landed" wording in this row described a tree main no longer has. The position half of the slice was CUT from main at `4255a549`: `RecordPosition`, `record_positions`, `row_destination_index`, `compute_new_position_of_dragged_record` and `compute_dropped_record_position` had zero call sites, so `cargo clippy --workspace --all-targets -- -D warnings` failed on `dead_code` (`/tmp/batchL-clippy.log`, `CLIPPY_RC=101`). The code is preserved on `origin/feature/record-drag@0148ccba`, the two-sided capture pair exists under `rust/parity/record-drag/` (`reference-2026-12-01-ref-*.png` vs `nudge-2026-12-01-port-*.png`, light and dark, mouse and keyboard), and the reference bundle proves the feature is real — so this is an unfinished port, not an invention. Row closes only when a consumer calls the helpers and a fresh capture pair is taken on that build (#221). No drag parity may be claimed for this tree.
| Authenticated cache-refresh + metadata-event E2E (single-flight, invalidation, hash repeat) — CLOSED by lane `2d50470b` (merged `4050e8f`/`400b069`): the decision is a tested `metadata_event_action` (refresh on a distinct collection hash, skip on a repeated one) and the two-sided measurement lives in `rust/parity/reference-cache-cadence-evidence.json` with the two verification tools `rust/tools/verify-metadata-cache-e2e.mjs` and `rust/tools/verify-reference-cache-cadence.mjs` | UI_PARITY.md "U2" Remaining | merged |
| Dashboard edit-mode surface (widget picker, drag, resize, tab bar, remove) + `NoWidgets` placeholder slug — LANDED by lane `1a716103` (merged `9295b0a3`): the edit-mode surface is ported on the reference's own geometry (`efe0a4f2`), the tab strip follows the reference's own Tab rules (`53aa604e`), the save dispatch the measurement proved broken is fixed and each mutation documents its own operation (`30b42690`), and the `NoWidgets` placeholder goes through the shared `AnimatedPlaceholder` (`84f4f67`). The lane's close-out records TEN open tasks with the two-sided evidence under `rust/parity/dashboards/` | UI_PARITY.md dashboards open tasks 6-7 | landed; the ten lane tasks stay open. The dashboard edit-mode view tree is deep enough to overflow the Rust compiler recursion limit in the TEST target (the compiler named `crates/front-app/src/dashboard.rs` and suggested the attribute) - main now carries `#![recursion_limit = "512"]`, matching the front-ui crate. The follow-up lane's page-layout server work (draft save + the `PageLayoutWidgetPosition` union shape) was merged, then REVERTED twice (`ad2b6947`, `ae89b2c4`) because it broke two order-dependent harness tests and the branch did not compile the server TEST target (`position_node` was out of scope). It is merged again now that the lane moved the union discriminator into its own module (`785e5ea0`), took the widget geometry from `position` with `gridPosition` as the fallback (`9141bcec`) and pinned the discriminator in the layout node tests (`ed1189ea`); the leftover unused import that clippy caught was removed in `19484d19` — `metadata::api::collections::reference_root_tests::page_layout_create_operations_return_the_reference_nodes` and `metadata::api::handlers::tests::page_layout_nodes_returns_typed_layouts_with_nested_tabs_and_widgets` (they pass in isolation, so the break is order-dependent) |
| Overlay motion — CORRECTED, the three flagged deltas were MEASUREMENT ARTIFACTS, not port gaps (lane `18c2a15f`, merged): re-capturing the port live against the stored reference leg (`parity/overlays/overlay-motion-2026-12-02.md`, `overlay-motion-transition-diff.json`) gives **before == after** — every overlay the port renders already animates on Twenty's tokens (`.t-menu-root` / `.t-popover-content` / `.t-select-popup` opacity 0.15s ease-out at `primitives.css:144/:162/:202`, side-panel width 0.3s). `menu-options` measures 0.15s ease-out on the port (the reference `all 0s` row is a listbox mis-grab); `popover-sort` / `popover-filter` are INLINE controls in the port (`record_index.rs:3314` native select, `:3378` filter-bar form), so there is no primitive node to transition and the 0.1s is the toolbar Filter hover background; `dialog-aggregate` DOES render as `.t-menu-root` at 0.15s (`record_aggregates.rs:6`). The REAL remaining gap WAS three missing CONTROLS in the record grid (sort-as-popup, the column-header menu and the add-column control) - that premise is STALE: the `feature/record-grid-controls` lane landed all three (`record_index.rs:1082-1088`, `:1191-1241`, `:1553-1560`, `:3939-3995`) and the motion of each primitive overlay then follows the reference tokens | `parity/overlays/overlay-motion-2026-12-02.md`, `parity/overlays/overlay-motion-transition-diff.json` | feature gaps (controls), motion itself matches |
| Introspection error contract: the reference answers `GraphQL introspection has been disabled, but the requested query contained the field "__schema"` for `__schema`/`__type` and ACCEPTS `__typename`; the port rejected `__typename` as an unknown field — CLOSED by lane `77ddd143` (merged `8d4d489`: the port now answers the reference's introspection-disabled message, accepts `__typename` at the root, validates the required `__type(name:)` argument and applies the subscription rule; evidence `rust/parity/backend/introspection-contract-2026-12-02-before.json` + `rust/tools/introspection-contract-probe.py`) | `rust/parity/backend/introspection-contract-2026-12-01.json`, `crates/server/src/metadata/api/selection.rs` | merged |
| Authenticated metadata / search / conditional-command behaviour + routed-panel record E2E + side-by-side visual diff of the shell — CLOSED by lane `6278bf4f` (merged `e1cfa2bc`): the command-menu empty copy and popup semantics now match the reference (`8fa3386b`), the shell E2E captures live under `rust/parity/ui/shell-command-panel-{port,reference}*.png` + `.json` (search-mode object filter, both record route shapes — `88f59918`), and the release frame-time measurement compares 8 surface/phase pairs: the port runs a 16.4–16.7 ms median frame interval (p95 18.3–18.7 ms) against the reference's 16.4–16.6 ms (p95 18.6–19.6 ms) — the same 60 fps cadence (`rust/parity/overlays/release-frame-times-{port,reference}.json`) | UI_PARITY.md "Shell" Remaining | merged |
| Dashboard chart transport and widget mutations — CLOSED by lane `986558f8` (merged `94d74044`, `a82e63e1`, `211bb910`): the port serves the reference's `barChartData` / `pieChartData` / `lineChartData` roots (`crates/server/src/metadata/api/chart_data.rs`), the reference contract is captured live (`rust/parity/dashboards/chart-data-reference-2026-12-01.json`: types, enums, real results, error wording), the PORT side is captured against that contract, and the bar-chart axis fields are validated in the measured reference order (`4725a692`, `0ba81623`) | UI_PARITY.md dashboards open task 1 | merged |
| AI leaf "missing integrations section" — the 51-vs-99 leaf count came from a STALE capture that fell through to `/settings/profile`; the section is already on main at 99/99. The lane's real fix is the reference NBSP inside the Authorization value (`settings.rs:3045`, pinned by a test) and the code-height gap was a stale bundle (closed by the DM Mono rebuild). Residuals: ~7px Monaco intra-line advance, and the copy button writes only `{origin}/mcp` | `rust/parity/settings/server-data/lane-settings-ai.json`, `feature/ai-leaf-integrations` | merged |
| Auth-probe rows — lane `2fd900d4` (MERGED `bd166382`) tabled the reference `User` shape and made the port serve `currentUser.workspaceMember`; its probe score went **69/80 → 74/80 with no regression** and the matched shape **108/156 → 124/156**. The remaining rows are the ordering cases plus the ten flat preference aliases still admitted on `User` (the front end must re-point them) | UI_PARITY.md auth-wording section, `rust/parity/backend/user-preference-shape-2026-12-02-before.json` | merged; the flat aliases are still open |
| The `User` type itself — CLOSED on main by `ab0676fa`: the registry carries the reference's 26 `User` fields (the 13 names the reference rejects are gone from both the registry and the DTO), the two client documents read the preference block from `currentUser { workspaceMember { … } }`, `userVars` / `previousOnboardingStatus` / `isWorkspaceCreator` / `supportUserHash` answer the reference's values, the leaf rule ("must have a selection of subfields") is enforced for all 114 object-typed fields of the 77 tabled types, and the did-you-mean threshold matches graphql-js. `tools/user-field-probe.py` scores **40 / 40** identical verdicts against the live reference and the preference document answers with no null leaf on both sides | `rust/parity/backend/user-type-parity-2026-12-02.md`, `rust/parity/backend/user-field-probe-2026-12-02.json` | closed |

## Rule for the next auditor

Do not promote a row to CLOSED because a test passes or a lane reported success. A row closes
when the artifact named in it exists in `rust/parity/` for BOTH sides (reference and port), the
comparison tool ran on those two artifacts, and the residual delta count is recorded. See
`rust/UI_PARITY.md` for the per-area ledgers and the `Evidence that must not be reused` section
for captures that do not certify a surface.

## Batch AZ (2026-12-05) — the front-ui auth-layout slice, the UI-tier capture and the first UI ledger

Batch AZ folds `d1d630e4` ("Drop the auth card wrapper so the layout hosts the reference's four blocks", plus the
`2026-12-05-5acc3433-ui` capture artifacts) into main as `bc7ba0cf`, gated by the canonical gate and re-measured
with the tracked instrument. **The commit message of that publish names the CI leg fix, which was already published
in batch AY; the AZ diff itself is the front-ui auth-layout slice, the UI-tier capture, the first
`GENERATED ui-parity-diff` ledger block in `rust/UI_PARITY.md`, and the API-surface re-measure.**

The UI tier now has a published ledger for the first time (the marker pair did not exist before). Both measured
rounds are in it with their limits stated per row: the 2026-12-04 round on tip `8af3d431` (welcome 55, signin 24
NOT the signed-in surface, password 192 NOT the password screen, toast 10 on `/welcome`, objects 327 on
`/objects/people`, welcome-common 0) and the 2026-12-05 round on `5acc3433` (welcome 42, signin 41 — the capture is
byte-identical to `welcome`, PNG sha `62e34cfe8dbb2133` / `2fb5dbe8ba4c095f` — password 120 with the same duplicate
DOM hash, toast 0 explicitly NOT a parity claim, objects 116 with distinct fingerprints). Per-divergence rows with
the port's file:line are still owed by the front-ui lane, and the animation/icon/interaction tier still has
evidence but no ledger.

Two measured facts that change the remaining close conditions: the meta-converge lane measured that FIVE of the
six `op-extra` rows are premise corrections rather than drops (the reference DOES publish counterparts for
`Workspace!`, `[RecordPermissionsResult!]!`, `FileWithSignedUrl!`, `FileUploadTarget!` and the logo roots), so
those rows close with the port keeping its root; only `SearchResultConnection!` has no reference counterpart. And
the nine still-un-armed roots are the carriers the auth lane's 29 route-extra rows are blocked on, which makes the
arming queue the auth lane's critical path.

## Refresh 2026-12-05 03:30 — the UI tier has a published per-divergence ledger, and batch BA is gating

`origin/main` = `3076acfd` (batch AZ published: the front-ui auth-layout slice `d1d630e4`, the UI-tier capture, and
the re-measured API ledger = **36 rows / 36 groups / 0 gaps**, measured `2026-12-05-bc7ba0cf-seeded` with
`BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`). Batch BA (the meta-converge target-4 fold `2757bf24`) is
in its canonical gate.

**The UI tier now has a published ledger** — the `GENERATED ui-parity-diff` block in `rust/UI_PARITY.md`:
**307 rows, 14 families, 3 surfaces, 0 rows unattributed** (the front-ui lane's two-sided captures at
1440x900, `tolerance: 0`), with a capture lineage (319 -> 248 -> 307 -> pending), a closed-families table
(toast 15->0, signin 41->12, password 120->55, objects 116->112) and a "Not claimed as fixed" section for the legs
suppressed with `textSelectors`/`ignoreSelectors`. The one row whose cause was measured on BOTH databases:
`created-by-cell-value` is a DATA difference (the reference's seeded person row has `createdByName=''` and a
member-backed actor; the port's row carried the column default `createdByName='System'`), so
`rust/tools/seed-parity-fixture.py` now seeds the reference's shape and updates an existing row instead of skipping
it.

Still open, with the owner:
- **API ledger, 36 rows**: 29 `route-extra` (auth-transport; the capability must be reachable on the reference's
  GraphQL auth roots and the port's answer must match the reference's), 6 `op-extra` (five are premise corrections
  that close once the arms land, one has no reference counterpart), 1 `introspection` (closes with meta-converge's
  signed-`__schema` group).
- **Seven arms still to WRITE** (meta-converge has the measured plan and the public auth-core fn for each, not the
  `handlers.rs` code): getAuthTokensFromOTP, getAuthTokensFromTwoFactorAuthenticationRecoveryCode,
  getAuthTokensFromSSOExchangeToken, signUpInWorkspace, initiateOTPProvisioning,
  generateTwoFactorAuthenticationRecoveryCode, generateTwoFactorAuthenticationBackupCodes. The remaining two roots
  (verifyTwoFactorAuthenticationMethodForAuthenticatedUser, stopImpersonation/impersonate) need either a public
  auth-core fn or a coordinated edit in `auth/**`.
- **UI tier rows**: the published 307 are the open tasks; the next measurable block is the `objects` set (65 + 11 +
  23 + 5 rows in `front-app/src/record_index.rs`).
- **Animation / transition / duration / easing tier**: evidence exists in `rust/parity/ui/` but was measured on the
  2026-12-01 tree, so it is NOT a row about the current tree until it is re-measured; the `GENERATED
  motion-parity-diff` block says so and lists the icon-tier rows that ARE measured.

## Refresh 2026-12-05 05:36 — batch BA/BB published; the API ledger is 29 rows; five lanes are running

Published state: `origin/main` = `bc01c13e` (the gated publish `882ee302` plus the ledger-splice repair).
Gate evidence on fold tip `31cf5e7f`: `FMT_RC=0`, `CLIPPY_RC=0`, three wasm clippy legs 0,
`HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`, 3565 passed / 0 FAILED, `GATE_DONE`; instrument
`BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`; verdict logs tracked under
`rust/parity/batch-ba/gate-2026-12-05-round1/`.

Measured API-surface ledger: **36 -> 29 rows / 29 groups** (label `2026-12-05-31cf5e7f-seeded`).

| family | rows | what it says | owner |
| --- | --- | --- | --- |
| `root-op-extra` | 4 | the PORT serves a root/result type the REFERENCE has no counterpart for — `metadata/api/selection.rs:4245` (`[RecordPermissionsResult!]!`), `:4300` (`FileUploadTarget!`), `:4329` (`FileWithSignedUrl!`), `metadata/builders.rs:96` (`SearchResultConnection!`) | meta-converge lane |
| `rest-route-extra` | 25 | the reference cannot route the path for ANY method the port registers, and the port answers anyway — `account_tokens.rs:58/:62/:66`, `routes.rs:19..:25`, `sso.rs:135`, `two_factor.rs:1845..:1853`, `workspace_lifecycle.rs:1577..:1581` | auth-transport lane |

Two splice defects in the ledger itself were found and repaired in `bc01c13e`: the api-surface
block had LOST its BEGIN marker to a substring match (a prose sentence embedding the literal marker
matched first), and the ui-parity block carried a NESTED duplicate marker pair. `sync_ui_parity`
now matches whole marker lines; the published ledger carries exactly one pair per generated block.

Lanes running for the next batch (model `efficient`, exclusive file ownership): meta-converge
`9162a9af`, core-introspection `83964a70`, front-ui `fa9e2d22`, auth-transport `5298ab07` (takeover
of the `runtimeState: error` session `c63f9ed8`), coverage-census `aa0c35f8`.

Tiers that have NO measurement yet (the census lane is producing that inventory now, from the live
reference, two-sided): the workflow engine (23 action types, 4 trigger kinds, Handlebars variable
resolution), AI agents / skills / MCP surfaces, app behaviour (modal, toast, side panel, command
menu, drag, cursor/focus) and every remaining page / panel / settings screen.

**The objective is NOT achieved**: 29 measured API rows are open, the UI tier has 4 open families
(toast 5, password 4, objects 68) plus 2 honest NOT_MEASURED rows (signin, welcome-common), and four
objective tiers have no measurement at all.

## Refresh 05:51:48Z — batch BE published: the API ledger is 23 rows

`origin/main` = **`433bf1ff`** (fold `d43dc97c` + the publish verdict). Gate on `d43dc97c`:
`FMT_RC=0`, `CLIPPY_RC=0`, three wasm clippy legs 0, `HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`,
`HARNESS_DB_STATE=reachable`, `HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE`
present, `GATE_RED` absent. Harness: **3568 passed / 0 failed** (11 result lines). Instrument:
`BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`, `ENV_APP_SECRET` matches `core.signingKey`.
Ledger label `2026-12-05-d43dc97c-seeded`.

**API-surface ledger: 29 -> 23 rows / 23 groups.** `rest-route-extra` **25 -> 19** (the auth lane moved
six REST flows onto their metadata carriers, and those six rows closed); `root-op-extra` **4**
(unchanged — MC owns them).

The 23 rows, by owner file:

- `rust/crates/server/src/auth/account_tokens.rs:58`, `:62`
- `rust/crates/server/src/auth/routes.rs:18`, `:19`, `:20`, `:21`
- `rust/crates/server/src/auth/sso.rs:135`
- `rust/crates/server/src/auth/two_factor.rs:1808` .. `:1814` (7 rows)
- `rust/crates/server/src/auth/workspace_lifecycle.rs:1577` .. `:1581` (5 rows)
- `rust/crates/server/src/metadata/api/selection.rs:4245`, `:4300`, `:4329`
- `rust/crates/server/src/metadata/builders.rs:96`

Prediction discipline: the band written before the measurement said 28-29 rows while the auth lane's
own commit named SIX moved flows — 29 - 6 = 23. The band, not the measurement, was the defect. When a
lane names a closure count, subtract it before writing the band.

**The objective is still NOT achieved**: 23 measured API rows open (19 auth, 4 MC), the UI tier has
toast 5 / password 4 / objects 68 plus 2 honest `NOT_MEASURED` rows, and four objective tiers still
have no measurement at all (workflow engine, AI agents/skills/MCP, app behaviour, the remaining
pages and settings screens).

## Refresh 11:44:57Z — batch BF published: the API ledger is 21 rows

`origin/main` = **`7ef16b00`** (fold `50f971c0` + the publish verdict). Gate on the fold tip:
`FMT_RC=0`, `CLIPPY_RC=0`, three wasm clippy legs 0, `HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`,
`GATE_DONE` present, `GATE_RED` absent. Instrument: `BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`,
`MEASURE_RC=0`.

**API-surface ledger: 23 -> ? rows / ? groups** (label
`2026-12-05-50f971c0-seeded`). Two rows closed, and both were predicted before the measurement:
core-introspection hid the `search` root from the core `__schema` while still serving it
(`op-extra` 4 -> 3; port `Query` 118 -> 117; port core types 672 -> 667 against the reference's 656
unchanged), and the auth lane dropped its seventh REST registration
(`/auth/otp/provision-user` -> the `initiateOTPProvisioningForAuthenticatedUser` carrier).

Remaining: 18 `rest-route-extra` rows (all in `rust/crates/server/src/auth/**`), 3 `root-op-extra`
rows (MC's plane-placement pins: `metadata/api/selection.rs` x2 + `metadata/builders.rs:96`).

## Refresh 12:14:58Z — batch BG published: the API ledger holds at 21 rows

`origin/main` = **`5a8e98e1`** (fold `d4539425` + the publish verdict). Gate: `FMT_RC=0`, `CLIPPY_RC=0`,
three wasm clippy legs 0, `HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`, `HARNESS_DB_STATE=reachable`,
`HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`. Instrument: `BUILD_RC=0`, `BIN_FRESH=1`,
`SEED_RC=0`, `MEASURE_RC=0`. Fold set: auth `4e862f81` + front-ui `711e9e3a`.

**API-surface ledger: 21 rows, unchanged** — inside the band stated before the measurement
("21 rows or fewer"). The auth lane's new tip closed no further API row: its seventh dropped
registration (`/auth/otp/provision-user`) was already folded in batch BF, and the three
`root-op-extra` rows stay open because the core-introspection tip that would close them
(`4d3b250e`) was folded in BF as well. So the three rows that close them are still ahead of the
core lane's next push: drop the core registrations `query/entry/graphql.rs:3940/:3988/:5177`
(recordPermissions), `:3942/:3994/:5359` (createFileUpload), `:3943/:4014/:5369`
(completeFileUpload) — the reference serves all three on /metadata ONLY — and the frontend callers
move with them (`front-core/src/file_upload.rs`, `front-app/src/record_merge.rs`, front-ui's files).

The UI block was re-spliced at BG's tip (`2026-12-05-d4539425`); read its family rows for the
created-by and motion families rather than the API count.

## Refresh 15:11:04Z — batch BK published: the API ledger is 18 rows, ALL of them auth route-extra

`origin/main` = **`c988bc7d`** (batch BK published `bed192b6` then `c78d9400`, plus the api-surface
block consolidation). Ledger: **18 rows / 18 groups**, and every row is `rest-route-extra` in
`rust/crates/server/src/auth/**`:
`account_tokens.rs:58`, `:62`; `routes.rs:18`, `:19`, `:20`, `:21`; `sso.rs:135`;
`two_factor.rs:1782`..`:1787`; `workspace_lifecycle.rs:1577`..`:1581`.
The `root-op-extra` family (3) and the `op-extra` family (2) are CLOSED - the core lane's removal of
the three core registrations (`query/entry/graphql.rs:3940/:3942/:3943` + their arms
`:3988/:3994/:4014` + their SDL lines `:5177/:5359/:5369`, replaced by the absence pin at `:8922`)
did exactly what the prediction said.

The reference's frame for a path it cannot route, measured over 36/36 legs: `http=404`,
`content-type=application/json; charset=utf-8`,
`{"message":"Cannot <METHOD> <path>","error":"Not Found","statusCode":404}` - that is the frame the
port's 18 dropped paths must answer.

**The objective is still NOT achieved**: 18 measured API rows open, the UI tier has open families
(`objects` 16/20 on the current tree vs the old 68, `toast` 5, `password` 4) plus 2 honest
NOT_MEASURED scenarios, the motion tier's column-header duration (0.075s vs 0.1s) is still open, the
census's 9 divergences are measured but not closed, and four objective tiers (workflow engine, AI/agents/
skills/MCP, app behaviour, the remaining pages) have only a census - of which five items are explicit
CEILINGS whose success frame can only be observed by mutating the read-only reference.

## Refresh 15:31:34Z — the published API ledger reads 21 rows (not 18), and the restore that fixed it

The completion map above said 18 API rows; the PUBLISHED ledger says **21**. Batch BH's publish
measured 21 (label `2026-12-05-4712b394-seeded`, commits `69a836f7b`/`4712b3946`, both in main), and a
later consolidation of a duplicated block had put BK's OLDER 18-row measurement back into the file -
so the ledger was three rows optimistic until it was restored from git history (`9b6d0995`). The rule
now in `rust/tools/batch/publish.sh`: every generated block must carry exactly one BEGIN and one END
marker, or the publish refuses to commit; and when two copies exist, the one with the NEWEST LABEL wins,
not the one that sits later in the file.

**The published 21 rows, all owned:**
- 3 `root-op-extra` - the reference serves `FileWithSignedUrl!`, `FileUploadTarget!` and
  `[RecordPermissionsResult!]!` on /metadata only, while the port still registers them on the core
  transport (`metadata/api/selection.rs:4245`/`:4300`/`:4329`; the core registrations
  `query/entry/graphql.rs:3940/:3942/:3943` with arms `:3988/:3994/:4014` and SDL
  `:5177/:5359/:5369`). Owner: the core lane's removal + MC's metadata-plane pins.
- 18 `rest-route-extra` - the reference cannot route each auth path for ANY method the port registers
  (`auth/account_tokens.rs:58`/`:62`, `auth/routes.rs:18`-`:21`, `auth/sso.rs:135`,
  `auth/two_factor.rs:1808`-`:1813`, `auth/workspace_lifecycle.rs:1577`-`:1581`). Owner: the auth lane,
  with the carrier arms in MC's file - the split is 11 rows on an unarmed carrier root, 5 rows whose
  blocker is the port's e2e legs expecting a cookie the reference never sets (the token is in the BODY),
  and 1 row (`/auth/workspace`) that has no root on either side and closes by dropping the registration.

**Still open beyond the API ledger**: the UI tier (`objects` 16/20 on the current tree, `toast` 5,
`password` 4, plus two NOT_MEASURED scenarios that resolve to the same screenshot as `welcome`), the
motion tier's column-header duration (0.075s vs 0.1s - one declaration in `record-table.css`), the nine
census UI/AI/MCP divergences, the workflow tier's TWO divergences (MCP_TOOL dispatch, Handlebars
resolution - a lane now owns `workflow/**`), and five CEILINGS whose success frames need a product
decision about a port-side dry-run endpoint. The census is also being extended to the five backend
surfaces no tier covered: webhooks, events, the job queue, migrations and permission rules.

## Requirement -> evidence -> owner -> state (15:38:53Z)

| objective requirement | the evidence that answers it | owner | state |
| --- | --- | --- | --- |
| every API endpoint / GraphQL operation / REST route | the api-surface ledger block (21 rows) + the census's root captures | auth lane (18 rows), MC + core lane (3 rows) | 21 open rows, each owned and measured |
| error contract | the census's refusal-frame captures + MC's carrier arms | MC | measured per root; the auth roots' frames are the open part |
| permission rule | census tier 5 (briefed) | census lane | census in progress |
| migration | census tier 5 + `rust/baseline/workspace-schema-2.61.0.sql` | census lane | census in progress |
| webhook / event / job queue | census tier 5 (briefed) | census lane | census in progress |
| workflow engine: 23 action types | `WorkflowActionType.ref.json` vs `.port.json` | census | MEASURED EQUAL (23/23, same order) |
| workflow engine: 4 trigger kinds | `triggers/WorkflowTriggerType.ref.json` vs `.port.json` | census | MEASURED EQUAL (4/4) |
| workflow engine: Handlebars / variable resolution | the reference's shared `resolveInput(toolInput, context)` vs the port's `parse_template_variable_with_fallback` (`workflow/variable/template.rs:96`) | workflow lane | OPEN |
| AI agents / skills / MCP | `mcp-ai/` capture pairs; the agent family 21/21 and skill roots 7/7 equal | MC (2 rows) + census | 2 OPEN rows (`McpServerTool` absent, the `mcpServers` FORBIDDEN gate), 1 CEILING (MCP_TOOL execution) |
| every page / panel / settings screen | the census's `frontend-pages/` route lists + the UI ledger's per-row table | front-ui + census | the six UI divergences + the route differences |
| empty state / cell renderer / filter-sort / keyboard / focus flow | the ui-parity ledger's per-family table with the port's `file:line` | front-ui | 3 password families, 7 objects families, 1 toast family |
| animation: transitions, duration, easing | the `GENERATED motion-parity-diff` block + `rust/tools/capture-motion-tokens.mjs` | front-ui | ONE family open (column-header 0.075s vs 0.1s) |
| icon colour + behavioural state | the same motion block | front-ui | measured |
| app behaviour: modal, toast, side panel, command menu, drag, cursor/focus | the census's `app-behavior/` capture pairs (both sides) | front-ui + census | measured; the port side is the open part |
| created-by cell | the ledger's byte-for-byte section (both cells `- `, flip rc 101) | front-ui | CLOSED two-sided |
| the four not-measured items | the reference's captured root list (no dry-run/preview/simulate/test/execute root) | census | CEILING - needs a product decision on a port-side dry-run endpoint |

The objective is NOT achieved: 21 measured API rows are open, the UI tier has open families, the motion
tier has one family, nine census divergences are measured but not closed, and five items are ceilings.

## Refresh 15:45:30Z — batch BH published: the API ledger is 18 rows, ALL of them auth route-extra

`origin/main` = `da427d60` (batch BH). Gate: `FMT_RC=0`, `CLIPPY_RC=0`, `HARNESS_RC=0`,
`HARNESS_RESULT_LINES=11`, `HARNESS_DB_STATE=reachable`, `HARNESS_DB_LOSS_LINES=0`,
`HARNESS_REDIS_REFUSALS=0`. Instrument: `BUILD_RC=0`, `BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`.

**The API-surface ledger is now 18 rows and every one is `rest-route-extra`** - the `root-op-extra` family
(3) and the `op-extra` family (2) are CLOSED. All six generated blocks carry exactly one whole-line
marker pair (api-surface, ui-parity, motion, census, census-rows, front-ui-rows), verified by
`rust/tools/batch/verify-batch.sh`.

Also settled this batch: the workflow RECOVERY leg that hung batch BL PASSES on a recreated harness
database (11 result lines, 0 FAILED) - so the hang was STALE STATE in the retained harness DB, not a
missing wake-up consumer. The coordinator recreated the database through the sanctioned helper
(`nudge_pg_recreate nudge_workspace_test`) and told the workflow lane to make the leg deterministic on a
RETAINED database (twice in a row, no recreate between) instead of chasing a product bug that does not
exist.

Batch BK is already folding (tip `078b5de1` = the census's backend census + the second front-ui
branch's add-column-icon fix), gate started 15:45:04Z.

## Refresh 15:47:34Z — the live state of the requirement map

| requirement | state now |
| --- | --- |
| API surface (endpoints / GraphQL / REST) | **18 rows, all `rest-route-extra`** (auth's 18 paths). The `root-op-extra` (3) and `op-extra` (2) families are CLOSED. The auth lane has published its carrier-readiness scoring for all 18 (`79c4a468`); meta-converge published the carrier-gap commit (`24b71ff4`); both are in the next fold's set. |
| error contract | one OPEN row now filed as `CO-1` in the ledger's coordinator block: `resendWorkspaceInvitation` carries `extensions.subCode` on the port where the reference carries none (`metadata/api.rs:112`, origin `auth/account_tokens.rs:1553`/`:1556`, forwarded `handlers.rs:2073`, and the existing pin never asserts the ABSENCE of the slot). Owned by the meta-converge lane, together with a new `error-subCode` leg in the differ so the class is SCORED. |
| permission rule / migration / webhook / event / job queue | MEASURED two-sided and live by the census lane (24k lines of captures); the concrete OPEN rows are the missing OBJECT types (`Webhook` CC-19, five event payload types CC-20, `EnqueuedJob` CC-21, four permission types CC-22 - all in `metadata/api/selection.rs`, owned by meta-converge), the port-only `accessGroupState` table (CC-16, reframed from "the baseline is short" to "the port has a table the reference does not") and the port-only core tables (CC-17, an architecture decision). CEILINGS with proof: CC-18 webhook delivery, CC-24 live event emission, CC-25 live job-queue shapes. |
| workflow engine | 23 action types and 4 trigger kinds MEASURED EQUAL; the two OPEN rows (MCP_TOOL dispatch channel, Handlebars resolution) are with the workflow lane, whose PRIORITY 0 was just CORRECTED: the recovery leg that hung batch BH's predecessor PASSES on a recreated harness database, so the hang was STALE STATE in the retained DB, not a product bug. The lane is now making the leg deterministic on a retained database. |
| AI agents / skills / MCP | agent family 21/21, skill roots 7/7, `McpServer` and `runAgent` shapes, metadata surface 27/27 + 14/14 all EQUAL; OPEN: `McpServerTool` absent, the `mcpServers` FORBIDDEN gate, plus the ceiling on MCP_TOOL execution. |
| frontend / UI / animation / app behaviour | the UI ledger carries 11 families with the port's `file:line` (3 password, 7 objects, 1 toast) and the census adds CC-11..CC-15 (column-drag handle, toast stacking z-index, focus/tabindex set, two unserved settings screens); the motion tier's one open family is the column-header duration 0.075s vs 0.1s; the created-by cell is CLOSED two-sided (the pin asserts `"- "`, flip rc 101). |

The objective is still not achieved: 18 measured API rows are open, the UI/motion families are open, nine
census divergences are measured but not closed, and six items are ceilings whose success frames need a
product decision (a port-side dry-run endpoint) or are unobservable by construction.

## 2026-12-05, end of session — what the next session must do FIRST

1. Read the BM3 gate verdict: `grep -E '^(HARNESS_RC|HARNESS_RESULT_LINES|HARNESS_DB_STATE|HARNESS_DB_LOSS_LINES|HARNESS_REDIS_REFUSALS|GATE_DONE|GATE_RED)' /tmp/gate-BM3-chain.log`.
   The static legs were already green (`FMT_RC=0`, `CLIPPY_RC=0`, three wasm legs `0`). The
   harness leg ran on a RECREATED `nudge_workspace_test` (0 workspace schemas) because the
   harness recreates that database for the NEXT run — the previous leg's 2574 leftover schemas
   were what made three db_tests red. The rule is in `AGENTS.md`.
   If it went green, `fold.sh BM3` publishes and pushes on its own (`origin/main` moves off
   `7994ad3b`). If it went red, the publish refused and nothing was pushed — recreate the
   database and re-gate under a NEW letter, never reuse a letter whose chain log exists.
2. `origin/main` is still `7994ad3b`; the local main carries the unpublished work:
   `89c7ded4` (CO-2, the workflow-run persistence layer measured equal), `3a052aef` (the eleven
   reference OBJECT type shapes + `rust/tools/capture-missing-type-shapes.py`), `437912f1` (the
   reference's 404 frame for the eighteen unrouted auth routes),
   `551359a0` (CO-3, the unmeasured GraphQL enum-label and field-list classes),
   `6688b4fd` (the AGENTS.md harness-database rule), plus the lane merges `bde732a2`
   (front-ui), `d5513753` (front-ui-2), `3acd26c6` (workflow-tier) and the BM2/BM3 ledger splices.
3. The BM4 waiter (`/tmp/bm4-fold-wait.sh`) folds the next moved lane tips into BM4 and prints a
   heartbeat every poll — a silent waiter is reaped by the session's process cleanup.
4. ONE gate per tree. Two gates on the same tree wrote the same chain log and produced a
   meaningless `WASM_CLIPPY_RC=99` (zero error tags, a finished build) and a refused publish.
5. The ledger still reads 18 rows, all `rest-route-extra`. The specs the auth lane needs are
   measured and committed (`437912f1`); the specs MC needs for CC-19..CC-22 are measured and
   committed (`3a052aef`); the enum/field-list class is filed as CO-3 for the census lane.
