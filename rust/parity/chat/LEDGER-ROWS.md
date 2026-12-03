# Chat-surface ledger rows (2026-12-03)

Lane: branch `feature/chat-surface`, worktree `.worktrees/chat-surface`, base `f5b737f2`
(reference captures salvaged by the owner), tips `535e9aef` + `3ece2b27`.
Evidence tree: `rust/parity/chat/` — `reference/` (23 two-sided capture artifacts),
`port/light` + `port/dark` + `port/cmp` (final round against bundle
`chat-bc5be130a53e0938.css`), `port/markers.txt` (gate + flip rcs),
`port/roots-table.md` (instrument-built per-root table, generator
`roots-table.py`). Nothing in `rust/UI_PARITY.md` was touched by this lane.

Rows for the batch owner to apply; every number below is from an instrument run
recorded in `port/markers.txt` or the saved JSON/PNG artifacts.

## (1) #235/#201 — `/chat/*rest` renders the reference surface, StubPage arm gone — TWO-SIDED (UI plane)

- Route: `<Route path=path!("/chat/*rest") view=ChatPage />` (`rust/crates/front-app/src/app.rs:326`);
  `grep -n StubPage app.rs` → 0 matches, clippy 0 warnings. Main `9d3e430f` still carries exactly
  2 `StubPage` lines (`app.rs:49` import, `app.rs:326` chat arm) — the 4-arm list in
  `rust/UI_PARITY.md`'s tail (`:301/:302/:316/:321`) is stale; batch N's auth-flow merge already
  removed the other three. After this branch lands, zero remain.
- DOM inside `div[data-page-surface="main"]` (`port/cmp/cmp-chat-light.json`, `cmp-chat-dark.json`):
  reference 134 nodes = port 134 on `/chat`; deltas 6 per theme, ALL in the drawer shell wrappers
  (`width 1220px vs 1219px`, rect `[220,0,1220,900]` vs `[221,0,1219,900]` × 3 outermost divs).
  Thread pairs (`cmp-chat-thread-*.json`): 32 = 32, deltas 7 = the same 6 + the parked
  `chat-actions-portal` x `[1428,-9999]` vs `[1440,-9999]` (12 px, see row 6).
- Pixel pairs (DPR 2, max-channel tolerance 2 after p3→sRGB normalization,
  `port/cmp/*-pixel.png` + `compare-objects-plane-pixels.py`):
  `/chat` light 15,234 px (0.002939), dark 21,872 px (0.004219); thread light 15,090 (0.002911),
  dark 21,739 (0.004193).
- Non-uuid splat (`/chat/not-a-uuid`): reference and port both render the new-thread surface
  (`cmp-chat-badsplat-light.json`, deltas identical to `/chat`) — the uuid classes
  (`is_thread_id`, `chat.rs:33`) split exactly the way the reference does.
- Pins: 14 chat tests + 11 layout tests pass (`GATE_ALL_RC=0`); all 11 flip legs red at 101 with
  the chat tests running, leg L restored green (`port/markers.txt` round 2).

## (2) `/inbox` lands on `/chat` on both sides — TWO-SIDED, redirect mechanics residual

- Reference capture at `/inbox` (`reference/_inbox-light-dom.json`) carries the same 134-node
  `/chat` surface; port `port/light/_inbox-light-dom.json` likewise (`cmp-inbox-light.json`, 6 deltas,
  same set). The port binds `<Route path=path!("/inbox/*rest") view=InboxRedirect />`
  (`app.rs:327`) and navigates to `inbox_target(tail)` (`utility.rs:40-48`, `:90-98`).
- Residual (code-level, not observable in these captures): upstream
  `packages/twenty-front/src/pages/inbox/InboxPage.tsx:229-231` redirects with React
  `<Navigate … replace />` (feature flag off), while the port's
  `navigate(&inbox_target(&tail), Default::default())` (`utility.rs:95`) pushes. Back-history
  behaviour differs; not measured here.

## (3) Progress ring cluster — applied + pinned — TWO-SIDED at 0 crop deltas

- Reference `ProgressRing.module.scss`: `.ring` `transform: rotate(-90deg)` (`:14`), `.track`
  stroke `color-mix(in srgb, var(--t-border-color-strong) 50%, var(--t-background-quaternary) 50%)`
  (`:22-31`). Port `chat.css` `.chat-ring-track` + `.chat-ring .chat-ring-track-circle` carry both;
  pinned in `chat.rs::the_chat_stylesheet_carries_the_measured_geometry`.
- Live-pixel crop `send-disc`/`header`/`greeting` = 0 on both themes; ring region inside
  `avatar-band` crop shows only the blink delta below.

## (4) Send-disc silhouette — `border-radius: 50%` alone renders a squircle on the port — applied + pinned

- The port emits a global `@supports (corner-shape: squircle) { *, *::before, *::after
  { corner-shape: var(--t-corner-shape, superellipse(2.2)); } }` default
  (`rust/crates/front-ui/src/tokens.rs:176-179`), so any "circle" element needs an explicit
  `corner-shape: round` opt-out (upstream does exactly that in
  `IconButton.module.scss:14-17`). `chat.css` scopes it to `.chat-icon-button.chat-icon-button--send`;
  injection probe measured 648→0 differing px on the send disc, and the same injection on prompt
  buttons (8→2,369) or header buttons (0→1,824) proves it must stay scoped.
- `send-disc` crop diff 0 light + 0 dark (`crop-diff.py`).

## (5) Assistant avatar masks — applied + pinned (line-anchored)

- `chat.css` `.chat-avatar-body` + `.chat-avatar-anim ._eye_15z29_2` carry
  `-webkit-mask-size/mask-size: 100% 100%`, `no-repeat`, and byte-identical data-URI masks
  (`AgentAvatar` `_eye_15z29_*`, `_root_1qqt5_*` module hashes in the reference bundle).
- Round-1 flip leg G proved the substring pin blind (`contains` was satisfied by the
  `-webkit-mask-size` twin); pins are now newline-anchored (`chat.rs:722-724`, commit `3ece2b27`)
  and leg G is red 101 in round 2 (`port/markers.txt`).

## (6) Wire roots over `/metadata` — CEILING (entitlement) + two PORT-ONLY rows

Per-root table instrument-built by `roots-table.py` into `port/roots-table.md`
(raw requests/responses saved as `reference/ops-roots-full.json`, `port/*/ops-port-*.json`).
The reference is read-only; all rows were captured with a seeded member token on both sides.

| row | root | reference | port | verdict |
| --- | --- | --- | --- | --- |
| 6a | `GetAiChatUsage` | FORBIDDEN `PERMISSION_DENIED` | `GRAPHQL_VALIDATION_FAILED` "more than one root field" (`metadata/api/graphql.rs:384`) | CEILING — port rejects the 2-root document at validation before reaching the AI plane |
| 6b | `GetAgentChatOpenThreadsSummary` | FORBIDDEN `PERMISSION_DENIED` | `data{agentChatOpenThreadsSummary:{…9 nulls…}}` (`service.rs:11671`, stub responder) | CEILING — port answers with data where the reference refuses |
| 6c | `ChatThreadProbe` | FORBIDDEN `PERMISSION_DENIED` | `NOT_FOUND` `THREAD_NOT_FOUND` (`ai/thread.rs` via `handlers.rs:253`) | CEILING — port checks thread existence before the AI entitlement flag; reference gates first |
| 6d | `FindManyAgentChatThreadsProbe` | validation + "Did you mean agentChatChannels or chatThread?" | same, minus the "Did you mean" | PORT-ONLY wording |
| 6e | `ChatMessagesProbe` | FORBIDDEN `PERMISSION_DENIED` | `data{chatMessages:[]}` (`service.rs:11786`) | CEILING |
| 6f | `AgentChatThreadProbe` | validation + "Did you mean chatThread or agentChatChannels?" | same, minus "Did you mean" | PORT-ONLY wording |
| 6g | `AgentChatChannelsProbe` | `Cannot query field "edges" on type "AgentChatChannel".` | byte-identical | TWO-SIDED |
| 6h | `AgentChatChannelsFlat` | FORBIDDEN `PERMISSION_DENIED` | `data{agentChatChannels:[]}` (`service.rs:11666`) | CEILING |

- The port's unknown-root fallback wording is short: `Cannot query field "{name}" on type.`
  (`ai/mod.rs:33-35`) — no `"Query"` type name, no did-you-mean suggestions. Both themes identical.
- The entitlement machinery itself exists in the port (`ai/errors.rs:78-79` carries the reference's
  exact `Entity performing the request does not have permission` / `User does not have permission.`
  strings); what differs is that these four roots resolve before any AI-permission gate.

## (7) Residuals measured on the final captures (open)

- 7a Avatar idle-blink: reference capture is mid-animation
  (`animationName=_defaultIdle_15z29_1`, `animationDuration=5.19s` on the eye node); the port
  renders the static face. `avatar-band` crop: 122 px light / 119 px dark. Closing needs the
  keyframe text from the reference bundle CSS, not a DOM re-capture.
- 7a' Tier pill: `tier-pill` crop 38/38 px both themes — reference bar width reads `3.1875px`
  against the port's `3.2px` (≤0.05 CSS px per bar × 5 bars).
- 7a'' Composer glyph rasterization: `composer-left` 13/12 px, `prompts` 8/22 px — text
  advance differences only; inside-main totals light 181 / dark 192 px.
- 7b Shell (outside `data-page-surface="main"`): light 788,468 px / dark 45,547 px — the drawer
  band `width 1220px vs 1219px` (DOM row 1) plus drawer background `#F9F9F9` (reference) vs
  `#FCFCFC` (port). Pre-existing shell residual, not owned by this lane.
- 7c Parked portal: `.chat-actions-portal` x `[1428,-9999]` vs `[1440,-9999]` — the port's parked
  portal sits 12 px left of the reference's (thread pairs only).
- 7d Favorites hrefs: reference shell carries 2 × `href=/objects/probes?viewId=a95ab180-…`
  (workspace-data-driven favorites); port carries `/objects/people` (+companies/dashboards/notes/
  opportunities). Fixture divergence, not a chat defect.
- 7d' The compare whitelist (`compare-chat-dom.py`) ignores `class`/`href` and does not store
  `stroke`/`transform`/`mask*`/`animation*`; those came from `style-probe-light.json` +
  upstream source + live injection probes (`probe-ring.mjs`, `probe-maskfix.mjs`,
  `probe-avatar.mjs`). The differ cannot see a future mask/animation regression blind.
- 7e Unreproducible generated ids: `base-ui-*` / `radix-*` node ids differ per load on both
  sides; excluded from DOM pairing.
- 7f Shell node-count drift: reference 239 (light) / 217 (dark) total document nodes vs port 288 —
  the compare scope above stops at `data-page-surface="main"`, so this is counted, not compared.

## (8) Non-vacuity — `bash rust/parity/chat/flip-chat.sh`

11 product flips (route binding, splat uuid classes, two node counts, send-button attributes,
uuid nibbles, mask lines, hairline, ring color-mix, ring rotation, send-disc shape) each leave
the chat filter red at rc 101 with `running 14 tests` actually matched; leg L restored green.
Round-1 leg G caught a blind pin (fixed, round 2 red). Full rcs in `port/markers.txt`.
