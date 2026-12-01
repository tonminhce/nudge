# Objective completion audit — Twenty CRM 2.61.0 → Nudge (Rust)

Audit date: 2026-12-01. Verdict: **PARTIAL** — the objective is not yet achieved; the open
rows are listed at the end with the lane that owns each one.

Every row below names the artifact that proves (or fails to prove) the requirement. A row is
CLOSED only when a live capture or a passing gate backs it — never on the strength of a
prose claim.

## Quality gates (the objective's precondition for claiming completion)

| Gate | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | last batch gate log, `FMT_EXIT=0` |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | `CLIPPY_EXIT=0` |
| canonical harness `rust/tools/test-workspace.sh` | 1521 server DB tests 0 failed; front-app 279/0 | `HARNESS_EXIT=0` |
| push to main | done, `origin/main` = `9691718` | `PUSH_EXIT=0` |

## Requirement-by-requirement

| # | Objective requirement | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Every animation/transition: enter/exit, hover, focus, active, loading, skeleton, view/table transitions, dialog/popover/menu motion, durations and easings | PARTIAL | `parity/ui/animations-token-inventory-2026-12-01.md` (app uses Twenty's duration tokens .075/.15/.3/1.5; the "0.14–0.2s cluster" and "53 missing keyframes" were CORRECTED as twenty-website artifacts), `parity/ui/animation-browser-checklist-2.61.0.md`, `parity/ui/transition-keyframe-decision-2026-12-01.md`, residuals closed by `f39a48a`/`08b6944` (5 CSS + `main.rs` assertion together). Still open: release-frame-time measurement for the overlays (U1 "Remaining"). |
| 2 | Every icon fully ported incl. colours and behavioural states | CLOSED | `parity/icons/icon-states-audit-2026-12-01.md` (22-row per-icon table: default colour + hover/active/disabled/focus) produced by a live CDP sweep against the authenticated reference with dispatched mouse/keyboard; `parity/icons/` holds 25 artifacts; the mapping is pinned by a unit test (`icon-states` lane `ee4057c`). |
| 3 | Complete backend surface: endpoints, GraphQL ops, error contract, permission rules, migrations, webhook, workflow, event behaviour | PARTIAL | `parity/backend/` (18 artifacts) + `parity/backend-surface-audit-2026-11-30.md`; 12 root ops shape parity (1581→0 deltas on objects); error-contract matrix measured live (variable coercion → 400 `BAD_USER_INPUT`, literal/field/unknown-arg → 200 `GRAPHQL_VALIDATION_FAILED`, validation before auth); the credential-wording probe now scores **69/80** (`parity/backend/auth-port-probe-2026-12-01-final.json`) and the 11 rows left are ORDERING cases, not wording; `Role.workspaceMembers` now serves the reference's workspaceMember id space plus `userEmail`/`userId`/`name`/`avatarUrl` with the reference's empty-string convention (`rust/parity/settings/leaf/roles-members-contract-2026-12-01.json`, live-verified); the export subscription now parses its bearer with the shared scheme extractor (case-insensitive, trimmed). Open: the remaining ordering rows, the dashboard chart transport / widget mutations, and the User-preference shape that keeps the six `bogus_subfield` rows open (the introspection error contract is closed below). |
| 4 | Complete frontend surface: pages, panels, settings screens, empty states, cell renderers, filter/sort UI, keyboard shortcuts, focus flow | PARTIAL | `rust/UI_PARITY.md` units U1–U5 + Shell each carry "Status: IMPLEMENTED" plus their named remainders; settings leaves cover all 12 sections (Members/Roles/Invite/Developers/Experience/Profile/Calendar/Data model/Layout/Apps/AI/Communication) with per-leaf node-pair diffs (`parity/settings/leaf/leaf-diff.md`); two-sided captures now exist for the Layout and AI leaves (`parity/settings/server-data/base-settings-{layout,ai}.json` + `.png` + `-wire.json`): the Layout leaf pairs 17/17 leaves, the AI leaf 99 reference vs 51 port leaves (the missing integrations block is a tracked row below); `parity/ui/hotkey-parity-table-2026-11-30.md` carries 112 shortcut rows; `parity/ui/empty-state-audit-2026-11-30.md`; `parity/ui/animation-browser-checklist-2.61.0.md` 49 rows; the authenticated cache-refresh + metadata-event E2E is closed with a two-sided measurement (`parity/reference-cache-cadence-evidence.json` + `tools/verify-metadata-cache-e2e.mjs`); overlays behaviour exercised in `parity/overlays/browser-evidence.json` (which also pins the reference commit, the candidate base commit and the candidate source diff sha256). Open: the rows in the next section. |
| 5 | Every detail: placeholder copy, empty states, tooltips, counts, formatting, page titles, favicons, scroll/cursor behaviour, token values | PARTIAL | `parity/ui/welcome-plane-alignment-2026-12-01.md`, `parity/dm-mono-font/EVIDENCE.md` (AI code-token box 14→16 px, vendored bytes with sha256), settings copy + 404 copy matched to the reference, page title/favicon work merged earlier. Open: the remaining avatar-tile node pair and the dashboard placeholder slug. |
| 6 | App behaviours: modals, toasts, side panels, command menu, drag interactions, keyboard shortcuts, cursor/focus flow | PARTIAL | `parity/overlays/browser-evidence.json` (focus trap/return, Escape/backdrop/outside dismissal, enter/exit opacity, inert cleanup, typeahead, Modal-over-Popover stacking, Tabs indicator), `parity/ui/command-menu-evidence.json` (Cmd-K, `/`, ARIA active descendant, stacking, focus return, overflow restoration), routed side panel with deep links + Escape restoration. Open: drag interactions in the record index. |
| 7 | Method: every item measured against the live reference, artifacts under `rust/parity/`, divergences recorded with file:line, no parity claim without a capture | CLOSED | 533+ artifacts under `rust/parity/` (ui 266, settings 99, dashboards 39, icons 25, reference 21, kanban 17, backend 17, performance 15, drawer 11, overlays 9, dm-mono-font 4, tools 2, auth 2, record-show 1, people-index 1); `rust/UI_PARITY.md` is the open-task ledger with file:line for every divergence; the reference container was never written to. |
| 8 | Batch discipline: one fmt/clippy/harness gate per batch, commit + push verified progress | CLOSED | every batch in this run: merge → fmt → clippy → harness → push only when all three exits are 0 (`rust/tools/test-workspace.sh`, DB 5433 + redis 6380); `origin/main` = `9691718`. |
| 9 | Frontend/backend performance and multithreading, measured not guessed | PARTIAL | `parity/performance/` (15 artifacts) + `rust/UI_PARITY.md` "Record-query performance (2026-12-01)". Measured on a 2001-person / 200-company / 19-bucket dataset: aggregate query p50 **9.28 → 4.49 ms**, p95 **14.21 → 5.65 ms**, 8-request throughput **198 → 323 rps**, 8-way concurrent p95 **52.12 → 37.37 ms** after the cached per-workspace runner blueprint (`cache-before-after-2026-12-01.json`); grid initial load at 1× CPU throttle 14 requests / first data row 520 ms, at 6× throttle 700 ms with the skeleton reappearing once before the fix and not after (`grid-people-port-t{1,6}-{before,after}.json`); query cold first wave and worker-thread spread recorded in `query-port-cold-first-wave.json` and `worker-thread-spread-2026-12-01.json`. Open: the release-frame-time measurement of the overlay animations. |

## Open rows (the objective is not achieved until each one is closed with a capture)

| Row | Where | Owner |
| --- | --- | --- |
| Authenticated side-by-side visual diff of the record index — `parity/people-index/` and `parity/record-show/` still hold only Nudge PNGs | UI_PARITY.md "U4" Remaining | lane `8fbd6fc1` (record-visual-diff) |
| Avatar-tile node pair, sticky header row, aggregate dropdown on the grid | UI_PARITY.md kanban/records sections | lane `8fbd6fc1` |
| "Add New" row at the bottom of the grid (open task 11) | UI_PARITY.md ≈ line 732 | lane `8fbd6fc1` |
| Record-index drag interactions (column reorder, affordance, motion, persistence) | UI_PARITY.md "U4" Remaining | lane `a9748e31` (record-drag-drop) |
| Authenticated cache-refresh + metadata-event E2E (single-flight, invalidation, hash repeat) — CLOSED by lane `2d50470b` (merged `4050e8f`/`400b069`): the decision is a tested `metadata_event_action` (refresh on a distinct collection hash, skip on a repeated one) and the two-sided measurement lives in `rust/parity/reference-cache-cadence-evidence.json` with the two verification tools `rust/tools/verify-metadata-cache-e2e.mjs` and `rust/tools/verify-reference-cache-cadence.mjs` | UI_PARITY.md "U2" Remaining | merged |
| Dashboard edit-mode surface (widget picker, drag, resize, tab bar, remove) + `NoWidgets` placeholder slug | UI_PARITY.md dashboards open tasks 6–7 | lane `1a716103` (dashboard-edit-mode) |
| Release-frame-time measurement of the overlay animations | UI_PARITY.md "U1" Remaining | lane `6278bf4f` (shell-e2e) |
| Introspection error contract: the reference answers `GraphQL introspection has been disabled, but the requested query contained the field "__schema"` for `__schema`/`__type` and ACCEPTS `__typename`; the port rejected `__typename` as an unknown field — CLOSED by lane `77ddd143` (merged `8d4d489`: the port now answers the reference's introspection-disabled message, accepts `__typename` at the root, validates the required `__type(name:)` argument and applies the subscription rule; evidence `rust/parity/backend/introspection-contract-2026-12-02-before.json` + `rust/tools/introspection-contract-probe.py`) | `rust/parity/backend/introspection-contract-2026-12-01.json`, `crates/server/src/metadata/api/selection.rs` | merged |
| Authenticated metadata / search / conditional-command behaviour + routed-panel record E2E + side-by-side visual diff of the shell | UI_PARITY.md "Shell" Remaining | unassigned |
| Dashboard chart transport and widget mutations (server side) | UI_PARITY.md dashboards open tasks 1–3 follow-ups | lane `986558f8` (chart-data-transport) |
| AI leaf "missing integrations section" — the 51-vs-99 leaf count came from a STALE capture that fell through to `/settings/profile`; the section is already on main at 99/99. The lane's real fix is the reference NBSP inside the Authorization value (`settings.rs:3045`, pinned by a test) and the code-height gap was a stale bundle (closed by the DM Mono rebuild). Residuals: ~7px Monaco intra-line advance, and the copy button writes only `{origin}/mcp` | `rust/parity/settings/server-data/lane-settings-ai.json`, `feature/ai-leaf-integrations` | merged |
| Remaining auth-wording rows (probe 65/80) | UI_PARITY.md auth-wording section | unassigned |

## Rule for the next auditor

Do not promote a row to CLOSED because a test passes or a lane reported success. A row closes
when the artifact named in it exists in `rust/parity/` for BOTH sides (reference and port), the
comparison tool ran on those two artifacts, and the residual delta count is recorded. See
`rust/UI_PARITY.md` for the per-area ledgers and the `Evidence that must not be reused` section
for captures that do not certify a surface.
