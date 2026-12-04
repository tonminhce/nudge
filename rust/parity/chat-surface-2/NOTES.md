# chat-surface-2 — reference-half capture notes (ledger task #201)

Baseline branch: `feature/chat-surface-2`, cut from main tip `d6e57e35` and merged to the published
tip `43ef3131` (`git ls-remote origin refs/heads/main`; the coordinator's stated base `44edebe4` is
its ancestor). The port anchors in §6 were re-verified against the merged tree — every line number
held except `chat.rs`, where `CHAT_NEW_TITLE` moved from `:8` to `:7`.
No `cargo` and no `rust/tools/test-workspace.sh` was run for **§§1–8** (the reference half), so every
number in those sections is a reference measurement. §9 is the port half; it builds this branch's
bundle with `rust/tools/build-frontend.sh` and serves it on a dedicated port, and it never starts the
canonical harness (port 3040 is the coordinator gate mutex).

Reference under test: `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (Twenty 2.61.0,
workspace "My Workspace", viewer 1440×900 @ deviceScaleFactor 2).
Both themes were driven through `Emulation.setEmulatedMedia` + `localStorage.theme` + reload;
the reference reports colours in `color(display-p3 …)` and a few in `oklab`/`rgb`, which is how
they are recorded here (no conversion).

## 0. Instrument and reproduce commands

`capture-ai-ref.mjs` (this directory) opens the session through
`rust/tools/ui-parity-cdp.mjs` `openSession()`, logs in from `NUDGE_CHAT_CREDS`
(minted by `python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json …`, never
printed), installs the mutation guard, then per route records: 5 timed loading samples +
screenshots, the full DOM dump with computed styles, a final screenshot, the interactive-target
list, per-target idle/hover/focus/active style snapshots with per-state diffs, a typing probe
(chat routes only), and the wire census.

    cd rust/parity/chat-surface-2
    export NUDGE_CHAT_CREDS="$(python3 -c 'import json;d=json.load(open("/tmp/nudge-ref-creds.json"));print(json.dumps({"email":d["email"],"password":d["password"]}))')"
    export CHROME_BIN="$(ls -d "$HOME"/.cache/puppeteer/chrome/mac_arm-*/chrome-mac-arm64/*/Contents/MacOS/* | head -1)"
    # route sweep + behavioural states + typing probe
    node capture-ai-ref.mjs origin=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 \
      theme=dark label=core routes=/chat,/chat/00000000-0000-4000-8000-000000000000,/inbox,/agents,/settings/ai,/settings/ai/models \
      type=1 maxTargets=12 out=/tmp/cs2-ref-dark-core
    # settings tab deep-links (hash addressing)
    node capture-ai-ref.mjs … theme=dark label=hash \
      routes=/settings/ai#mcp,/settings/ai#models,/settings/ai#skills,/settings/ai#tools,/settings/ai#usage,/settings/ai#overview \
      maxTargets=0 out=/tmp/cs2-ref-dark-hash
    # selector-driven state pass (section 5)
    node capture-ai-ref.mjs … theme=light label=named named=1 maxTargets=0 \
      routes=/chat,/chat/00000000-0000-4000-8000-000000000000,/settings/ai#mcp out=/tmp/cs2-ref-light-named
    # tab-bar probe including pseudo elements (section 3.4)
    node capture-ai-ref.mjs … theme=dark label=bar routes=- tabs=mcp out=/tmp/cs2-ref-dark-bar
    # animation/keyframe probe (section 4.1)
    node capture-ai-ref.mjs … theme=dark label=kf keyframes=1 maxTargets=0 type=0 \
      routes=/chat,/chat/00000000-0000-4000-8000-000000000000 out=/tmp/cs2-ref-dark-kf

`project-dom.py <dump.json> <out.json> [depth]` reduces a raw dump to the `[data-page-surface="main"]`
subtree plus every `aria-*`/`data-testid`/animated node; the tracked artifacts are projections.
A raw dump is a **flat** list of node records `{i, depth, parent, tag, cls, attrs, text, rect, vis,
style}` rooted at `body` (depth 0–25 measured), not a nested tree — the projection rebuilds the
nesting from `parent`. Nothing in this leg emits a separate per-pass "lens" file; the viewport and
node counts live in `summary-<theme>-<label>.json` (`width`, `height`, `routes[]`).

### 0.1 The pair, end to end (one command per half)

The ad-hoc invocations above are what the two tracked drivers now encode. Both halves are produced by
one instrument with `side=reference|port`, and every leg echoes an rc marker into its log — the verdict
is read from `CAPTURE_<theme>_<label>_RC=`, `PORT_CAPTURE_DONE`, `REF_CAPTURE_DONE`, `PIX_*_RC=`,
`PIXDIFF_DONE`, never from an exit code of the wrapper:

    # reference half (READ-ONLY: guard stays on, creds read from /tmp/nudge-ref-creds.json, never printed)
    ONLY="core core2 hash named bar kf typing menu" THEME="light dark" \
      sh rust/parity/chat-surface-2/ref-run.sh
    # port half: serves THIS worktree's bundle on NUDGE_PORT=3041 (3040 is the gate mutex, never bound)
    ONLY="core hash named bar kf paths typing menu" THEME="light dark" \
      sh rust/parity/chat-surface-2/port-run.sh
    # 16 pixel legs through the repo's own differ, then stage the tracked subset
    THEMES="light dark" sh rust/parity/chat-surface-2/pixel-diff.sh
    SIDES=port sh rust/parity/chat-surface-2/stage-artifacts.sh
    SIDES=ref LABELS="menu typing" sh rust/parity/chat-surface-2/stage-artifacts.sh
    # the two-sided pair: reference artifact vs port artifact per surface (§10)
    OUT=/tmp/cs2-pairs THEMES="light dark" sh rust/parity/chat-surface-2/pair-diff.sh
    python3 rust/parity/chat-surface-2/pair-index.py
    python3 rust/parity/chat-surface-2/pair-classify.py
    LABELS=none SIDES="ref port" sh rust/parity/chat-surface-2/stage-artifacts.sh

The pair legs echo `PAIR_<surface>_<theme>_RC=` / `PIXPAIR_<surface>_<theme>_RC=` and end on `PAIRS_DONE`;
`pair-classify.py` ends on `CLASSIFY_LEGS=`, `SHELL_INSET=`, `ANIM_PHASE=`, `OFFSCREEN=`, `STRUCTURAL=`.

Analysis tools in this directory, all reading the raw `/tmp` dumps: `project-dom.py` (projection),
`geometry.py` (rect digest, §9.4), `diff-sides.py` (two-sided style/state/typing diff, §§9.5/9.8),
`icon-census.py` (§9.5.1's per-control colour and shape table), `icon-pairs.py` (glyph + hidden-state
paired by the labelled control that owns it), `icon-wrapper.py` (the `aria-hidden` wrapper walk of §9.5.1),
`svg-subtree.py` (verbatim svg/path attributes under a labelled button), `named-state-dump.py` (one named
control's full state object). `pair-diff.sh` and `pair-index.py` are the §10 driver and roll-up (they read
the staged pair JSONs, not the dumps); `pair-classify.py` reads the raw dumps again because it needs the
class tokens behind each delta index. `menu` is the single-target `namedSel` leg; `typing` is the isolated
three-path input probe; both exist so a finding does not depend on the order of the 19-target `named`
walk.

## 1. Read-only posture (proof, and what it cost)

The guard is `Fetch.enable` on `*metadata*`/`*graphql*` POST; a document whose operation keyword is
`mutation` is failed with `Aborted` and counted. Nothing was written to the reference.

| route (dark, `core` pass) | query/subscription ops seen | aborted mutation attempts |
| --- | --- | --- |
| `/chat` | 12 | `AddQueryToEventStream` ×8, `TrackAnalytics` ×4 |
| `/chat/00000000-…-000000000000` | 12 | ×19, ×6, `UpdateWorkspaceMemberSettings` ×2 |
| `/inbox` (lands `/chat`) | 12 | ×28, ×11, ×2 |
| `/agents` | 13 (adds `FindManyAgents`) | ×35, ×13, ×3, **`CreateOneAgent` ×2** |
| `/settings/ai` | 13 | ×50, ×15, ×3, `CreateOneAgent` ×2 |
| `/settings/ai/models` (404 page) | 13 | ×59, ×17, ×3, `CreateOneAgent` ×2 |
| selector pass (`named`, light / dark) | 12 | `/chat` 211 / 227, thread 271 / 298, `#mcp` 326 / 369 aborts |

Ops observed on `/chat` (union of both themes): `GetCurrentUser`, `GetPublicWorkspaceDataByDomain`,
`FindMinimalMetadata`, `FindManyApplications`, `MyConnectedAccounts`, `GetAiChatUsage`,
`GetAgentChatOpenThreadsSummary`, `FindOneWorkspaceMember`, `AggregateProbes`, `FindManyProbes`,
`OnEventSubscription` (subscription), plus one anonymous query.

Two consequences that bound this leg:

1. `AddQueryToEventStream` is aborted on every navigation, so the reference's live event stream is
   never registered in this session — no streamed message can arrive, therefore **running/finished
   run states are not observable here at all** (section 4).
2. `/agents` auto-attempts `CreateOneAgent` (×2) and renders an error panel (§3.5). Because the guard
   aborted that mutation, the error cannot be attributed to the reference alone.

## 2. Route reach and node census (light and dark, identical counts)

| requested | landed | nodes | visible | skeleton at settle | screenshot |
| --- | --- | --- | --- | --- | --- |
| `/chat` | `/chat` | 239 | 215 | 0 | `artifacts/light-core/_chat-light.png`, `artifacts/dark-core/_chat-dark.png` |
| `/chat/00000000-0000-4000-8000-000000000000` | same | 137 | 119 | 0 | `artifacts/{light,dark}-core/_chat_00000000_…png` |
| `/inbox` | **`/chat`** | 239 | 215 | 0 | `artifacts/dark-core/_inbox-dark.png` |
| `/agents` | `/agents` | 153 | 139 | 0 | `artifacts/{light,dark}-core/_agents-*.png` |
| `/settings/ai` | `/settings/ai` | 869 | 724 | 0 | `artifacts/{light,dark}-core/_settings_ai-*.png` |
| `/settings/ai/models` | same path | 1137 | 1091 | 0 | `artifacts/{light,dark}-core/_settings_ai_models-*.png` |
| `/settings/ai#mcp` | same | 869 | 724 | 0 | `artifacts/{light,dark}-hash/_settings_ai_mcp-*.png` |
| `/settings/ai#models` | same | 610 | 503 | 0 | `artifacts/{light,dark}-hash/_settings_ai_models-*.png` |
| `/settings/ai#skills` | same | 470 | 362 | 0 | `artifacts/{light,dark}-hash/_settings_ai_skills-*.png` |
| `/settings/ai#tools` | same | 9453 | 8616 | 0 | `artifacts/{light,dark}-hash/_settings_ai_tools-*.png` |
| `/settings/ai#usage` | same | 454 | 348 | 0 | `artifacts/{light,dark}-hash/_settings_ai_usage-*.png` |
| `/settings/ai#overview` | same | 869 | 724 | 0 | `artifacts/{light,dark}-hash/_settings_ai_overview-*.png` |

Measured conclusions from this table:

* `/inbox` is not a distinct surface in this build — it redirects to `/chat` (byte-identical census).
* `#overview` measures exactly the same as `#mcp` (869/724, same text): the OVERVIEW tab is absent
  and the tab list falls back to its default tab, consistent with `IS_AI_CHAT_INBOX_ENABLED` off.
  The visible tab list measured is `MCP, Models, Skills, Tools, Usage` (+ a `+5 More` overflow).
* `/settings/ai/models` (path addressing) is the reference 404 — body text contains
  "Off the beaten path", 1137 nodes. Settings tabs are hash-addressed only (§3.4).
* Node `rect` extents (recomputed from the raw dumps, `nodes[].rect`) are the same on **every route in
  both themes except the AI-settings panels**: `max(x+width) = 1840` (= viewport 1440 + the 400px
  side-panel shell, §3.6) and `max(y+height) = 900`. Exceptions: `#models` reaches y 1009.3,
  `#tools` reaches y 13131.5 (its 9453-node table), and `/settings/ai` / `#mcp` / `#overview` reach
  **16,777,708 × 16,777,799** — two Monaco internals (`div.lines-content.monaco-editor-background`
  16,777,216×16,777,216 at 492,583 and `div.view-rulers[role=presentation][aria-hidden=true]`
  16,777,216×0). That is 2^24 px, Monaco's virtual canvas, not a layout defect; it does mean any
  bounding-box-based diff of those routes must exclude `role=presentation` and `monaco-*` nodes.
  The reference's AI settings embedding Monaco is already recorded upstream
  (`rust/parity/settings/leaf/reference-settings-ai.json`, 26 `Monaco` mentions), so this section only
  adds the measured rect.

## 3. DOM + computed style of the surfaces the reference actually has

### 3.1 New-chat surface — `/chat`

Captured from `GET /chat`, both themes; geometry identical across themes, colour differs.
Node structure inside `[data-page-surface="main"]` (1220×900 at x=220):

| node | selector / class evidence | rect (x,y,w,h) | measured style |
| --- | --- | --- | --- |
| header band | `div` under main, first child | 221,0,1219,48 | inner `minHeight: 48px`, gap 8px |
| title cell | `div.s9pz9l0` text `New chat` | 233,15.5,59.14,16 | 13px/600, colour p3 0.2 (light) / 0.922 (dark) — **a plain `div`, not a button**; it is not in the interactive pool (`text:New chat` → no match in the selector pass) |
| header actions | `a[role=button][aria-label=Home]`, `button[aria-label=Close]`, `button[data-testid=page-header-side-panel-button]` | 1340/1372/1404, 11.5, 24×24 | colour p3 0.4/0.702, radius 16px, bg p3 0 0 0/0.02 (light) / 1 1 1/0.031 (dark), `transition: background 0.1s ease` |
| scroll area | `div.s1av20bc` | 221,48,1219,264.78 | — |
| empty-state block | `div.sgg9rh2` | 462.5,324.78,736,162.44 | gap normal |
| assistant avatar | `span[data-shape=circle][data-color=blue][data-size=40][data-animated=true]` | 810.5,324.78,40×40 | inner `span._eye_*` carries `animation: _defaultIdle_15z29_1 5.19s ease-in-out` (both eyes, both themes) |
| greeting | `h2` "How can I help you?" | 706.27,388.78,248.47,26.44 | **24.05px / 600**, colour p3 0.2 / 0.922 |
| suggested prompts | `div.syk0zjy` > 3 `button` | 608.63,439.22,443.75,32 | gap 8px; buttons 149.25/132.3/146.2 × 32, radius 16px, 13px/500, colour p3 0.4/0.702, bg p3 0 0 0/0.02 |
| provider banner | `[data-status=error]` | 462.5,495.22,736,40 | minHeight 40, radius 16, gap 12, colour **p3 0.83 0.329 0.324 both themes**, bg `rgba(243,0,13,0.08)` light / `rgba(255,23,63,0.176)` dark; icon `tabler-icon-info-circle` 16×16; text "No AI provider is configured on this instance." |
| composer | `div.sqdj8yx` | 462.5,543.22,736,80 | minHeight **80px**, radius **20px**, gap 8, bg p3 0 0 0/0.02 light / 1 1 1/0.031 dark |
| editor | `div.tiptap.ProseMirror[contenteditable=true][role=textbox]` | 471.5,552.22,718,24 | minHeight 24, 13px/400, `cursor: text`, `transition: all 0s` |
| actions row | `div.soyfdzc` | 471.5,590.22,718,24 | left group `div` 76×24 gap 2 (`input` 0×0 + 3 ghost buttons), right group 74×24 gap 8 (tier 42×24, send 24×24) |

Icons are Tabler outline glyphs (`svg.tabler-icon-*`): every sampled `svg` reports
`fill: none` with `pathFills` all `none`, so glyph colour comes from `color`/`stroke = currentColor`,
not from a fill attribute. One exception: the context/usage button reports `iconFill: rgb(0, 0, 0)`.

### 3.2 Thread surface — `/chat/<uuid>` with an unknown id

Measured: 137 nodes / 119 visible in both themes (`core` pass; the lighter `named` pass with no state
sampling measured 136 / 110, so ±1 node and ±9 visible is sampling noise on this route).
`[data-page-surface=main]` present, title "Twenty", body text ends at
`Untitled`. Structure: header band (48px) with `div.chat-thread-title`-equivalent text **`Untitled`**
at 238,15.5,49.33,16 in colour p3 **0.506** (dimmed) 13px/600, one header button (command menu) at
x=1404 — **no Home/Close pair** — then two zero-height bands and one empty content container
(`div.sg8pz2n` 1219×852). No `contenteditable`, no chips, no greeting, no banner, 0 skeleton nodes.
Screenshots: `artifacts/{light,dark}-core/_chat_00000000_…-{theme}.png`.

So for a thread that does not exist, the reference renders a header-only shell; the message list and
composer nodes are simply not created. The port's `ChatThreadView`
(`rust/crates/front-app/src/pages/chat.rs:462-492`) renders the same shape (title + empty bands) —
that pairing still needs the port-side capture to be recorded as matched.

### 3.3 Loading state (measured timings)

Samples taken from the navigation start; `at` is the nominal delay, `real` the measured elapsed time
(`real` runs ahead because each sample writes a screenshot). From
`summary-<theme>-core.json → routes[].loadingSamples`.

`/chat`, light:

| at | real | nodes | `document.readyState` | surface | skeleton | spinner |
| --- | --- | --- | --- | --- | --- | --- |
| 120 | 224 | 2 | interactive | false | 0 | 0 |
| 400 | 608 | 2 | interactive | false | 0 | 0 |
| 900 | 1260 | 2 | complete | false | 0 | 0 |
| 1800 | 2482 | 216 | complete | **true** | **8** | 1 |
| 3500 | 4296 | 238 | complete | true | 0 | 1 |

`/chat`, dark:

| at | real | nodes | `document.readyState` | surface | skeleton | spinner |
| --- | --- | --- | --- | --- | --- | --- |
| 120 | 214 | 2 | interactive | false | 0 | 0 |
| 400 | 622 | 2 | interactive | false | 0 | 0 |
| 900 | **1631** | **98** | complete | **true** | **14** | 0 |
| 1800 | 2650 | 238 | complete | true | 0 | 1 |
| 3500 | 4427 | 238 | complete | true | 0 | 1 |

`/chat/<uuid>` reached its 136-node shell at real 3439 (light) / 2431 (dark) with **0 skeleton and 0
spinner nodes at every sample**, and stayed at 136 through the 3500 sample — the settled dump then
counts 137.

The skeleton pass is therefore **run-dependent, not theme-dependent**: the light run was caught with
8 skeleton nodes still painted at 2482 ms, the dark run with 14 at 1631 ms (and 98 nodes total, i.e.
mid-hydration). Elements counted match
`[class*=skeleton i], [data-skeleton], [aria-busy=true]`. Screenshots:
`artifacts/{light,dark}-core/_chat-load{120,400,900,1800,3500}-{theme}.png` and the thread-route
equivalents.

### 3.4 Settings → AI: tab bar and the five panels

Deep-link addressing (measured): the visible tab items are anchors with
`href=/settings/ai#mcp`, `#models`, `#skills`, `#tools`, `#usage`. None carries `role=tab` (every one
reads `role: "link"`) and none carries `aria-selected` (all read `null`); the **active** one carries
`aria-current="page"` (`a[href="/settings/ai#mcp"]`), the other four carry nothing. The reference
renders the tab list **twice**: an off-screen measurement instance (`button` elements at `y = -9951`,
no `href`, no `aria-current`, and it is the only instance that also renders `+5 More`) and the visible
instance (`a` at `y = 48`). `tabs-<theme>.json` holds two records (`via: initial` and `label: mcp`) and
they are **identical** — 868 nodes / 602 in `main` in both, same five `#` anchors — so re-clicking the
already-active MCP tab changes nothing measurable.

Active/inactive computed style (the five entries whose `href` contains `#` in
`artifacts/{light,dark}-bar/tabs-{theme}.json` → `tabRecords[].tabs[]`; identical in both records):

| tab | rect (visible instance) | colour light / dark | weight | element border-bottom | `::after` (light / dark) |
| --- | --- | --- | --- | --- | --- |
| MCP (active) | 642,48,66,40 | p3 0.2 / 0.922 | 500 | `0px … none` | `content:""`, h `1px`, w `65.75px`, bottom `0px`, radius `0px`, bg p3 0.2 / 0.922 |
| Models | 712,48,82,40 | p3 0.4 / 0.702 | 500 | `0px … none` | same box, bg `rgba(0,0,0,0)` |
| Skills | 797,48,69,40 | p3 0.4 / 0.702 | 500 | — | bg transparent, w 68.5px |
| Tools | 870,48,69,40 | p3 0.4 / 0.702 | 500 | — | bg transparent, w 69.4531px |
| Usage | 943,48,76,40 | p3 0.4 / 0.702 | 500 | — | bg transparent, w 75.7031px |
| +5 More (off-screen instance only) | 614,-9951,88,40 | p3 0.4 / 0.702 | 500 | — | bg transparent, w 88.125px |

So the indicator is a 1px pseudo-element painted with the primary font colour at the **text width**,
not an element-level border; `boxShadow` is `none` on every tab. Tab bar row height 40px,
`font-weight: 500` for active and inactive alike, and the whole row is centred inside the 1220px main
area (span 642…1019, centre 830 = main centre).

Hover behaviour of the tab strip was measured in the index pass
(`artifacts/{light,dark}-core/_settings_ai-states-{theme}.json`, targets `MCP`, `Models`, `Skills`,
`Tools`, `Usage`, `+5 More`) — and **those six targets are the off-screen instance, not the visible
anchors**: every idle record has `rect [x, −9951, w, 40]` and
`class="_button_1tycy_1 _tab_3srqk_37 _button_quwcq_1"` with `data-variant=ghost`,
`data-color=neutral`, `data-size=sm`, and only MCP carries `data-active="true"` (Models and `+5 More`
have no `data-active`). Their styles match the visible instance — active p3 0.2 / inactive 0.4,
`font-weight: 500`, `background-color: rgba(0, 0, 0, 0)`, `box-shadow: none`, widths 65.75 / 81.67 /
88.13 px (their text widths), height 40 — and each declares `transition: background 0.1s ease`. All six
report `changed: {}` across hover, focus and active in both themes.

That is the limit of the measurement: **no hover state was captured for the visible
`a[href$="#<tab>"]` anchors.** The bar pass hover-walked the eight controls nearest the strip
(`artifacts/{light,dark}-bar/tab-hover-{theme}.json` → `{idx, idle, hover, delta}`) and they are two
unlabeled scroller buttons (`background 0.1s ease`, bg `rgba(0,0,0,0)` → p3 0 0 0/0.039 light /
1 1 1/0.059 dark), `Home` and `Settings` (`background, color, gap / 0.15s, 0.15s, 0.3s`), and four
settings-sidebar links `Profile` / `Experience` / `General` / `Data model` (`transition: all 0s`,
bg → 0.039 and colour 0.4 → 0.2 light / 0.702 → 0.922 dark, `iconColor` following). `Settings`, which
is the current page, shows **zero** delta because it already sits at the primary colour.
The only visual difference between the active and inactive visible tab is therefore the colour
(0.2 / 0.922 vs 0.4 / 0.702) plus the `::after` bar, as measured in the settled state. For the port
side of that point: `assets/settings-leaf.css` declares no `.settings-tab:hover` or `:focus` rule
(measured 0 occurrences of each), so the declarations agree — the rendered pair still needs the port
capture.

Panel content per tab (measured text head + tag census; the counts are the same in both themes):

| tab | nodes (vis) | svg / path / a / button / input | distinguishing content |
| --- | --- | --- | --- |
| `#mcp` | 869 (724) | 52 / 157 / 32 / 13 / 2 | "Quick install" (ChatGPT official app), "Manual configuration", an MCP client configuration code block (Monaco `textarea.inputarea`), "Other clients" — see the measured link census below |
| `#models` | 610 (503) | 39 / 123 / 17 / 13 / 3 | "Models — Choose the default modes for people and agents"; rows "AI chat — Model used when you chat with Twenty — Fast", "Agents — Model agents use when they run on their own — Fast"; "Choose automatically — Twenty fills each level with the best model that…" |
| `#skills` | 470 (362) | 38 / 110 / 18 / 14 / 3 | header action **New Skill**; "Skills — Use filter to see existing skills or create your own"; table head `Name`, `App` |
| `#tools` | 9453 (8616) | 1121 / 2481 / 411 / 15 / 3 | header action **New Tool**; "Tools — Use filter to see existing tools or create your own"; rows `Activate Workflow Version`, `Add Page Layout Tab`, `Add Page Layout Widget`, `Assign Role To Workspace Member`, `Compute S…` — one icon per row (1121 svg), depth 8–13 relative to main |
| `#usage` | 454 (348) | 36 / 108 / 17 / 13 / 2 | "AI Usage — Organization — Track AI consumption across your workspace." + gating card "Organization feature — AI usage analytics is available with an Organization key." |
| `#overview` | 869 (724) | identical to `#mcp` | falls back — no OVERVIEW tab rendered |

The `#mcp` panel measured 747 nodes / 568 visible (light) and 846 / 673 (dark) in the `named` pass
versus 869 / 724 in the `hash` pass for the same URL; the difference is settle timing (the Monaco
block and the client list finish later), which is why the route census in §2 is taken from the `hash`
pass.

`#mcp` external controls measured in `artifacts/dark-bar/tabs-dark.json` (`tabRecords[0].tabs`,
all class `sgro0yi`) — 15 links, and the port has to render the same set:

| label | scheme / host |
| --- | --- |
| `Open` | `https://chatgpt.com/apps/twenty/asdk_app_6a0ac8d7e28c8191a58ea65bb0ca3d5c` |
| `Install` ×4 | `https://cursor.com/en/install-mcp`, `vscode:mcp/install`, `goose://extension`, `lmstudio://add_mcp` |
| `Docs` ×10 | `docs.cline.bot`, `zed.dev`, `docs.devin.ai`, `manual.raycast.com`, `docs.warp.dev`, `jetbrains.com/help`, `geminicli.com`, `docs.aws.amazon.com/amazonq`, `librechat.ai`, `docs.augmentcode.com` |

The `Install` payloads embed the instance MCP endpoint
(`http://ws-17jjf9u2…localhost:3001/mcp`) with the literal placeholder
`"Authorization":"Bearer <YOUR_API_KEY>"` — verified by decoding the base64 config; no credential is
present in any artifact.

### 3.5 Agents surface — `/agents`

Measured 153 nodes / 139 visible, dark and light alike. Body text: `Agents`, `Create`, then
**"Something went wrong / We could not load your Agents. Please try again later."** The wire census
shows `FindManyAgents` did fire and `CreateOneAgent` was aborted ×2 (§1), so this error panel is a
guard-coupled observation, not a clean reference behaviour. The wire record carries only
`{url, kind, operationName, roots}` and no status or body (`netlog` is empty on every pass), so the
cause is **undetermined** from this evidence: it could be the aborted create, an error inside the
`FindManyAgents` response, or a genuine no-provider state. Screenshots:
`artifacts/{light,dark}-core/_agents-{theme}.png`. What is usable as evidence is the error-state DOM
itself (its node structure and styles are in `artifacts/*-core/_agents-*-main.json`); the populated
agent list stays BLOCKED.

### 3.6 The side-panel shell (present on all eight routes, both themes)

Every settled dump contains **exactly one** `<aside class="s1kdkk32">` at depth 7, and it is the
reason `max(x+width)` reads 1840 on a 1440 viewport (§2). Measured:

| property | value (light) | value (dark) |
| --- | --- | --- |
| attributes | `{}` — no `role`, no `aria-modal`, no `data-state`, no `inert` | same |
| rect | 1440, 0, **400 × 900** | same |
| `width` / `height` | `400px` / `900px` | same |
| `display` | `flex` | same |
| `transform` / `opacity` | `none` / `1` | same |
| `backgroundColor` | `color(display-p3 1 1 1)` | `color(display-p3 0.09 0.09 0.09)` |
| `boxShadow` | `none` | same |
| single child | `div.s1d81ouv`, rect 1441, 0, 399 × 900, `backgroundColor: rgba(0, 0, 0, 0)` | same |

So the closed panel is **not** hidden by `transform`, `opacity`, `visibility` or an `inert`/`aria`
state — it is a laid-out, fully-painted 400px column parked immediately right of the viewport, and its
child is empty on every route captured here (no text, no further descendants in the dump). The port's
`--t-side-panel-default-width: 400px` (`assets/tokens-light.css:1043`,
`assets/tokens-dark.css:1039`) matches the measured width, but
`front-app/src/side_panel.rs:639` renders its shell as
`<aside class="record-side-panel" role="dialog" aria-modal="true" data-state=open|closed inert>` —
a different hiding mechanism and a different accessibility surface. Which of the two the reference
actually exposes when a panel is *open* is not observable from this workspace (§4 blockers: opening a
thread panel requires a chat run).

## 4. Run-queueing pair (queued / running / finished) — BLOCKED, with the reachable proxies

Nothing in this leg can produce a real run:

* the workspace has **no AI provider** ("No AI provider is configured on this instance.", §3.1), so
  no run can start;
* starting one requires a mutation (`CreateOneAiChatMessage`-class), which the guard aborts by design;
* the thread list is empty — `GetAgentChatOpenThreadsSummary` returned no rows and the sidebar shows
  no thread items;
* the live stream is not attached because `AddQueryToEventStream` is aborted on every navigation.

So the three run states are recorded below as **upstream source declarations** (read-only files in
the local 2.61.0 checkout — not captures; no measured values may be attributed to them):

`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/twenty-front/src/modules/ai-chat/`

| file | what it declares |
| --- | --- |
| `composer/components/AiChatQueuedMessages.tsx` | renders only when `aiChatThreadFetchedMessages.queuedMessages` is a non-empty array and `threadId` is defined; per message `text`, `isRemovable` (from `isAiChatQueuedMessageRemovable`, gated on `isAiChatInboxEnabled` + read-only thread), optional `sender` (name via `getAiChatSenderLabel`, absolute avatar URL) |
| `composer/components/AiChatQueuedMessageList.tsx` | `COLLAPSED_QUEUED_MESSAGE_COUNT = 3`; header `Queued` (`Text size md weight medium color primary`) + count (`size sm color light`); queue container `background transparent.lighter`, `1px solid border.medium`, **no bottom border**, radius `md md 0 0`, gap `spacing[1]`, margin-inline `spacing[2]`; item min-height `spacing[8]`, radius `sm`, hover/`:focus-within` bg `transparent.light`; non-sender rows render `IconCornerDownRight size 16`, sender rows render `Avatar size sm shape circle`; removal is `LightIconButton size sm` with `IconTrash`, `aria-label="Remove queued message"`; overflow renders a ghost `Button` with `IconChevronDown`/`IconChevronUp` labelled `{n} more` / `Show less` and `aria-controls`/`aria-expanded` |
| `components/ShimmeringText.tsx` | `animation: shimmer-wave 1s infinite linear`; background = `linear-gradient(90deg, font.color.light 0%, font.color.primary 50%, font.color.light 100%)` clipped to text, `background-size: 200% 100%`, `background-position: -200% top`; keyframes move `background-position` 200% → −200%; `@media (prefers-reduced-motion: reduce)` sets `animation: none`, `background: none`, restores `-webkit-text-fill-color: currentColor` |
| `components/AiChatSkeletonLoader.tsx` | one `SkeletonLine height 20 borderRadius border.radius.mdRound` inside `StyledAiChatContentContainer` (`flex:1`, padding `spacing[3]`) |

Reachable proxies that were actually measured in this leg:

| candidate proxy | measured result |
| --- | --- |
| composer empty → filled (`type=1`, text "Parity probe, never sent" typed into `div.tiptap`) | editor `class` gains `ProseMirror-focused`, text present, rect 718×24, minHeight 24px, 13px/400, colour p3 0.922 (dark). Button census 20 before / 20 after and **zero style deltas** on `Send message`, `Fast`, `Add files…`, `Context and usage…` — with no provider, typing does not brighten or enable anything. `artifacts/{light,dark}-core/_chat-typing-{theme}.json` + `.png` |
| skeleton during hydration | 8 skeleton nodes at real 2482 ms (light) / 14 at 1631 ms (dark) → 0 by 3500 ms on `/chat`; 0 at every sample on the thread route (§3.3) |
| assistant avatar idle motion | `animation: _defaultIdle_15z29_1 5.19s ease-in-out` on both eye spans (§3.1) |
| model-tier control in a locked state | `[aria-label="Fast"]`: `cursor: not-allowed`, colour p3 0.6 (light) / 0.506 (dark), font-weight 400, and **no delta in hover/focus/active** (§5) |
| queued list | not reachable: `AiChatQueuedMessages` returns `null` unless a thread with queued messages exists |

### 4.1 Measured transition/animation surface (dark, `keyframes=1`)

Source: `artifacts/dark-kf/_chat-keyframes-dark.json` and the thread-route twin. The reference page
carries **19 top-level `@keyframes` rules** on both chat routes. Four match the run-state name
pattern, verbatim:

| rule | frames as shipped |
| --- | --- |
| `shimmer-wave-s1mdoo3h` | `0% { background-position: 200% 0px; } 100% { background-position: -200% 0px; }` |
| `blink-s1wm3at` | `0%, 100% { opacity: 1; } 50% { opacity: 0; }` |
| `developer-mode-caret-blink-s1b83kyq` | `50% { opacity: 0; }` |
| `animated-circle-loading-animatedCircleLoadingSpin-cetqbid` | `0% { transform: rotate(0deg); } 100% { transform: rotate(360deg); }` |

`animatingNow` (the elements actually running an animation at capture time) on `/chat` is exactly the
two avatar eye spans:

    span._eye_15z29_2._leftEye_15z29_26   _defaultIdle_15z29_1  5.19s  ease-in-out  fill:none  infinite
    span._eye_15z29_2._rightEye_15z29_31  _defaultIdle_15z29_1  5.19s  ease-in-out  fill:none  infinite

On `/chat/<uuid>` `animatingNow` is **empty** — the header-only shell animates nothing.

Two findings the port has to answer:

* `shimmer-wave` and `blink` are **loaded but applied to nothing** on either chat route, which is
  consistent with there being no run in progress — so the shimmer contract is only verifiable as a
  stylesheet presence plus the keyframe text above; the actual `animation` shorthand the reference
  puts on a running message could not be observed (§4 blockers).
* The `_defaultIdle_15z29_1` frame text is **not** in `wantedRules` even though the name matches the
  scan pattern: the rule is not reachable from the top level of any scanned sheet (CSS-module sheet
  loaded separately or nested in a group rule). The animation is measured live through
  `getComputedStyle`, its keyframe text is not measured. Gap, not a pass.

## 5. Behavioural state / icon colour table (selector pass)

Source: `artifacts/{light,dark}-named/*-named-{theme}.json`, produced by resolving one explicit
selector per control and sampling `idle → hover → focus → active` (300 ms per state, `Escape` +
pointer-away between controls). Deltas are against that control's own idle snapshot.
Clip screenshots are `artifacts/{light,dark}-named/_chat-<name>-hover-{theme}.png`.

**Which URL each row was measured on** (the per-state `idle.url` field, identical in both themes).
Each route pass starts on its own URL and the `active` clicks move the SPA mid-pass, so the rows are
not all from the pass' nominal route:

| pass | controls sampled on the pass' own URL | controls sampled elsewhere |
| --- | --- | --- |
| `/chat` | composer-add / dictation / context / tier / send / editor, `greeting-h2`, `provider-banner`, the three chips, `header-home` (12) | `header-command-menu`, `nav-search`, `nav-collapse`, `nav-home`, `nav-settings` → all on `/objects/probes?viewId=a95ab180-aeec-437f-b059-83eb2e95cec7` |
| `/chat/00000000-…` | `header-command-menu`, `nav-search`, `nav-home` | `nav-settings` → the Probes URL above; the 15 chat-only selectors are absent (correct for this route) |
| `/settings/ai#mcp` | `greeting-h2` (the panel's own `h2`, not a greeting), `nav-search`, `nav-home` | `nav-settings` → the Probes URL above; `header-home`, `header-command-menu`, `nav-collapse`, all chat controls absent |

Not resolved on any route: `text:New chat` (the reference renders it as a plain `div`, §3.1) and
`button[aria-label="Close"]`. The latter **is** in the settled `/chat` DOM dump at 1372,11.5,24×24 —
it simply no longer existed when its turn came, for the reason below.

The `active` leg of `header-home` is a real click on a live link: it moved the SPA to
**`/objects/probes?viewId=a95ab180-…`** — the reference header "Home" button does not go to `/`.
The nav-rail rows below are therefore global-chrome evidence measured on the Probes view, not
`/chat`-specific evidence.

Light theme values, dark in brackets where they differ:

| control (selector) | idle colour | hover | focus | active | transition |
| --- | --- | --- | --- | --- | --- |
| `[aria-label="Add files, records or skills"]` | colour p3 0.4 [0.702], bg transparent, radius 16px, 24×24 | bg **p3 0 0 0/0.039** [1 1 1/0.059] | bg 0.039 + ring `outline-style none→solid`, `outline-width 3px→2px`, `outline-color → p3 0.276 0.384 0.837` | bg **p3 0 0 0/0.078**, same ring | `background 0.1s ease` |
| `[aria-label="Start dictation"]` | identical to add | identical | identical | identical | `background 0.1s ease` |
| `[aria-label^="Context and usage"]` | colour p3 0.4, `iconFill rgb(0,0,0)` | identical | identical | identical | `background 0.1s ease` |
| `[aria-label="Fast"]` (tier pill, 42×24) | colour p3 0.6 [0.506], fw 400, `cursor: not-allowed` | **no change** | **no change** | **no change** | `background 0.1s ease` (inert) |
| `[aria-label="Send message"]` (24×24) | colour p3 0.6, bg p3 0.922 [0.133], radius **50%**, `cursor: default` | **no change** | **no change** | **no change** | `background 0.1s ease` (inert) |
| `[data-page-surface="main"] [contenteditable=true]` | colour p3 0.2 [0.922], `cursor: text` | n/a | `document.activeElement` flips true, no style delta | same | `all 0s` |
| `text:Create a workflow` / `Create a record` / `See what I can do` (chips, 32px tall) | colour p3 0.4, bg **p3 0 0 0/0.02**, radius 16px | bg **p3 0.945** | bg 0.945 + blue ring | bg **p3 0.922** + ring | `background 0.1s ease` |
| `a[role=button][aria-label="Home"]`, `[data-testid=page-header-side-panel-button]` | colour p3 0.4, bg p3 0 0 0/0.02 [1 1 1/0.031] | bg p3 0.945 [**rgba(255,255,255,0.059)**], same radius, glyph colour unchanged | bg 0.945 + ring [0.059 + ring] | bg **p3 0.922** [rgba(255,255,255,0.09)] + ring | `background 0.1s ease` |
| `button[aria-label="Search"]`, `button[aria-label="Collapse sidebar"]` | colour p3 0.4 [0.702], bg transparent, radius 12px [8px], rect 32×32 [24×28] | bg p3 0 0 0/0.039 [1 1 1/0.059] | 0.039 [0.059] + ring | 0.078 + ring | `background 0.1s ease` |
| `button[aria-label="Home"]` (nav rail, current page) | colour p3 0.2 [0.922], bg p3 0 0 0/0.039 [1 1 1/0.059], radius 8px, rect 28×24.5 | already primary — colour unchanged, bg 0.071 [0.09] | same + ring | same + ring | `background, color, gap` / `0.15s, 0.15s, 0.3s` / ease |
| `button[aria-label="Settings"]` (nav rail) | colour p3 0.6 [0.506], bg transparent, radius 8px | **colour p3 0.6 → 0.2 [0.506 → 0.922]** and `iconColor` follows, bg → 0.02 [0.059] | same + ring | same + ring | `background, color, gap` / `0.15s, 0.15s, 0.3s` |
| tab buttons `MCP` / `Models` / `Skills` / `Tools` / `Usage` / `+5 More` (`/settings/ai`, index pass — the **off-screen** instance at `y = −9951`, `button[data-variant=ghost][data-size=sm]`, §3.4) | active colour p3 0.2 [0.922] + `data-active="true"`, inactive 0.4 [0.702], fw 500, bg transparent, shadow none | **no delta** | **no delta** | **no delta** | `background 0.1s ease` (declared, never observed firing) |
| `[data-status="error"]` (provider banner), `[data-page-surface="main"] h2` | §3.1 values | **no delta in any state** | none | none | banner `transition: height, min-height / 0.15s / ease`; h2 `all 0s` |


Four measured rules the port-side comparison has to answer:

1. **Icon glyph colour does not change on hover/active for the composer and header controls** —
   only the background tint changes (0 → 0.039 → 0.078 for `data-emphasis=standard`,
   0.02 → 0.945 → 0.922 for the outline/ghost variants). Colour *does* change on the nav rail
   (0.6 → 0.2) because those items animate `color` as well as `background`.
2. Focus is expressed as an outline (`2px solid p3 0.276 0.384 0.837`), not a box-shadow;
   `boxShadow` stayed `none` throughout.
3. Disabled controls (`Fast`, `Send message`) produce **zero** measurable state delta in either theme.
4. Across every sampled control in the four index passes only **two** `transition` shapes appear
   (`summary-<theme>-<label>.json → routes[].transitions`, and no third shape occurs on any route):
   `background / 0.1s / ease` on the composer/header/chip/tab controls, and
   `background, color, gap / 0.15s, 0.15s, 0.3s / ease, ease, ease` on the nav-rail items. Nothing
   animates `transform` or `opacity` on hover. A third shape, `all / 0s / ease`, was measured only in
   the bar pass's sidebar links (`tab-hover-<theme>.json`) — `0s` duration, so no animation there
   either.
5. Hover/focus/active never move a box. Each named record stores a `rect: [x, y, w, h]` per state.
   Comparing every non-idle `rect` against its own `idle` rect across all six selector passes
   (`artifacts/{light,dark}-named/*-named-{theme}.json`: `/chat` 51 comparisons ×2 themes, thread 12 ×2,
   `#mcp` 12 ×2) gives **150 comparisons, 0 changed**. So a port-side comparison may assert geometry
   equality across states and confine the state contract to `background-color`, `color`, `outline-*` —
   no `transform`/`box-shadow` delta is expected anywhere.

## 6. Port-side anchors this evidence points at (not changed in this leg)

All paths relative to `rust/crates/`. Verified present on `d6e57e35`; each is a concrete gap
against a measured reference number, and none is claimed fixed.

| # | port anchor | measured reference | what the port does today |
| --- | --- | --- | --- |
| 1 | `front-app/assets/chat.css:102-143` (`.chat-icon-button`, `--ghost`, `--send`, `--tier`) and `:304` (`.chat-prompt-button`) — the file has **0 `:hover`, 0 `:focus`, 0 `::after`** rules | §5: bg 0 → 0.039 (hover) → 0.078 (active), chips 0.02 → 0.945 → 0.922, ring `2px solid p3 0.276 0.384 0.837`, `transition: background 0.1s ease` | idle appearance only; no hover/active/focus-ring state at all |
| 2 | `front-app/src/settings.rs:491` (`SettingsSection::Ai => AiSettings()`) and `:3356` (`fn AiSettings`) | §3.4: five panels measuring 869 / 610 / 470 / 9453 / 454 nodes with distinct headings and header actions (`New Skill`, `New Tool`) | one MCP-only panel rendered for every tab index |
| 3 | `front-app/src/settings.rs:2788-2794` (`AI_TABS` hrefs `/settings/ai/{models,skills,tools,usage}`) + `:2749-2757` (`leaf_tab_index`) | §2/§3.4: reference tab anchors are `href=/settings/ai#<tab>`; the path form `/settings/ai/models` renders the reference 404 ("Off the beaten path", 1137 nodes) | path-addressed tabs, so deep links point at URLs the reference does not serve |
| 4 | `front-app/assets/settings-leaf.css:260-284` (`.settings-tabs`, `.settings-tab { border-bottom: 2px solid transparent }`, `.settings-tab-active { border-bottom-color: … }`) | §3.4: element `border-bottom-width: 0px` / `style: none`; indicator is `::after` h 1px, w = text width (65.75px for MCP), `bottom: 0`, painted with the primary font colour; row height 40, weight 500 both states | 2px element border instead of a 1px pseudo bar; no `::after` in the file |
| 5 | `front-app/src/pages/chat.rs:7` `CHAT_NEW_TITLE = "New chat"` (rendered into `div.chat-title` at `:399`) | §3.1: the reference's "New chat" is a non-interactive `div` (233,15.5,59.14,16, 13px/600, colour 0.2/0.922) and the sidebar control is labelled **"New conversation"** | needs the port-side capture to see whether the port makes the title focusable/labelled differently |
| 6 | `front-app/src/pages/chat.rs` + `assets/chat.css` — no `skeleton`/`shimmer` identifiers anywhere in either file | §3.3: 8 (light) / 14 (dark) skeleton nodes mid-hydration on `/chat`, 0 on the thread route; §4.1: `shimmer-wave-s1mdoo3h` measured as `200% 0px → -200% 0px` on the reference, plus the upstream `AiChatSkeletonLoader` (one 20px line, `mdRound`) and `ShimmeringText` (`shimmer-wave 1s infinite linear`, gradient light→primary→light, `background-size: 200% 100%`, reduced-motion off) | no loading/skeleton/shimmer contract on the chat plane |
| 7 | `front-app/src/pages/chat.rs:462-492` (`ChatThreadView`) | §3.2: 136 nodes, `Untitled` at colour p3 0.506 13px/600, single command-menu button, empty 1219×852 content container, no composer | shape agrees; awaiting the port capture to record the pair |
| 8 | `front-app/src/app.rs:320-327` (`/settings/*rest`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`) | §2: reference `/inbox` redirects to `/chat`; `/agents` renders a list surface whose populated state was not observable | routes exist; the `/inbox` redirect target and the agents error/list pair need measuring |
| 9 | wire: `front-app/src/pages/chat.rs` and `front-core` call sites | §1: reference `/chat` issues `GetAiChatUsage`, `GetAgentChatOpenThreadsSummary`, `OnEventSubscription`, `FindManyProbes`, `AggregateProbes` (12 ops); `/agents` adds `FindManyAgents` | op-by-op comparison is a port-side task |
| 10 | `front-app/src/side_panel.rs:639` and `:985` (`<aside class="record-side-panel" role="dialog" aria-modal="true" data-state=… inert>`) | §3.6: the reference's shell is `<aside>` with **no attributes**, 400×900 at x=1440, `transform: none`, `opacity: 1`, background = the surface colour (`p3 1 1 1` / `p3 0.09 0.09 0.09`), one empty 399×900 child, present on all 8 routes × 2 themes | closes the panel by `data-state`/`inert`/dialog semantics instead of by layout position; `--t-side-panel-default-width: 400px` already agrees with the measured width |
| 11 | `front-app/src/settings.rs:3105` (`<button class="settings-tab settings-tab-more" type="button">{overflow}</button>`, fed by `AI_TAB_OVERFLOW = "+5 More"` at `:2813`) and the tab anchors at `:3086-3101` | §3.4: the reference's **visible** instance is 5 `a[href="/settings/ai#<tab>"][role=link]` with no overflow item; `+5 More` exists only in the off-screen measuring instance (`button[data-variant=ghost][data-size=sm]` at `y = −9951`), which the port has no equivalent of (0 hits for `9951`/`10000px` in `src/` and `assets/`) | renders `+5 More` unconditionally as a visible button in the one tab instance, so both the item set and the instance count differ from the measured reference |

## 7. Caveats on the numbers above

* **The index-driven state pass is not reliable; §5 is the authority.** Measured resolution per
  route (`<slug>-states-<theme>.json`, `sampled` = a record with all four states, `skip` =
  `no-live-match`):

  | pass | `/chat` | thread | `/inbox` | `/agents` | `/settings/ai` |
  | --- | --- | --- | --- | --- | --- |
  | light `core` (before the Escape patch) | 1/12, skip 11 | 7/7 | 1/12, skip 11 | 8/9, skip 1 | 12/12 |
  | light `core2` (patched) | 1/12, skip 11 | 5/7 (4 exact + 1 loose) | — | 6/9, skip 3 | 9/12, skip 3 |
  | dark `core` (patched collector) | 3/12 (1 exact + 2 loose), skip 9 | 5/7 | 3/12, skip 9 | 6/9 | 10/12 |
  | dark `core2` (patched) | 1/12, skip 11 | 4/5, skip 1 | — | 6/9, skip 3 | 3/12, skip 9 |

  `CAPTURE_light_core2_RC=0` and `CAPTURE_dark_core2_RC=0` (`/tmp/cs2-ref-*-core2.log`), tallies from
  `artifacts/{light,dark}-core2/summary-*-core2.json`. `/chat` is **stable at 1 sampled / 11 skipped in
  every patched run of both themes**, so the failure there is structural, not a transient. The
  run-to-run spread is largest on `/settings/ai` (12/12 → 9/12 → 10/12 → 3/12) because the target pool
  depends on which panel and how many tool rows have hydrated by sampling time.

  Adding `Escape` + pointer-away after every `active` press did **not** repair `/chat` (11 skipped
  before and after). The unresolved records there are the five unlabeled composer/ghost buttons whose
  `tag + class + label` signature is identical (`button / _button_1tycy_1 _button_1qwl0_1 / ""`), i.e.
  the matcher has no unique shape to lock onto, plus the three prompt chips and the editor. A pool
  shift is also real but secondary: in the dark pass two targets resolved at `liveIndex` 41/42 against
  collected indices 16/17. So this pass is reported only as the source of the `transitions` census
  (§5 rule 4) and of the routes where it resolves cleanly.
* A *resolved* index-pass record is not necessarily a *visible* control. On `/settings/ai` the six tab
  targets matched the reference's off-screen measuring instance (`rect [x, −9951, w, 40]`, `button`
  elements) rather than the visible anchors, because both instances carry the same labels and the
  collector takes the first match (§3.4). Treat `sampled = n` as "the matcher locked onto something",
  and read each record's `rect` to know which instance it measured.
* The selector pass presses real controls, so client-side view state shifts during a pass (e.g.
  `button[aria-label="Collapse sidebar"]` toggles the nav rail, so the light pass measured the rail
  controls at 32×32 while the dark pass measured them at 24×28). Per-state `url` and `nav` fields are
  recorded in each artifact so a navigation is visible in the data; nothing in the reference database
  changed (§1).
* Which named selectors resolve is itself evidence of surface composition, and §5's URL table shows
  it: the composer, greeting, chips and banner exist **only** on `/chat`; the thread route resolves
  the header command-menu button and the nav rail and nothing else; the settings route resolves an
  `h2` (a panel heading, not a greeting) and the nav rail. `text:New chat` never resolves because the
  reference renders that string in a plain `div` (§3.1).
* Colours are `display-p3` as reported by Chrome on this display; comparing them against the port's
  sRGB CSS variables needs the same p3→sRGB conversion the existing compare tool applies.
* Screenshots are 1440×900 @ 2 device pixels; the clip captures are 2× scaled crops of one control.
* Reference access tokens expire in ~30 min; every pass logged in fresh rather than reusing a token.
  Credential and token values are never written into an artifact: the DOM dump redacts any
  `localStorage` key matching `/token/i`.

## 8. Tracked artifacts

### 8.1 Whole-directory tally after the port half

`sh rust/parity/chat-surface-2/stage-artifacts.sh` (with `SIDES=port`, then `SIDES=ref LABELS="menu
typing"`, then the pairs pass `LABELS=none SIDES="ref port"`) leaves **972 files / 52,496 KB in 33
artifact directories**: 415 files / 22,628 KB in the 15
reference dirs (§8.2), 445 files / 26,736 KB in the 15 `port-*` dirs, 16 files / 64 KB in
`pixdiff/`, 59 files / 1,096 KB in `pairs/` (§10), and 37 files / 1,972 KB in `pairs-settings/` (§10.1).
The whole directory is 990 files / 52,724 KB — the extra 18 are this file plus the 17
tracked scripts listed in §0.1, which are the reason the artifact counts are reproducible rather than
narrated.

Per-side directory sets are symmetric except for two documented cases: the reference has
`{light,dark}-core2` (the Escape-patched index re-run, §7) and the port has
`{light,dark}-paths` (the settings plane is path-addressed there, §9.6); the `kf` leg is dark-only on
both sides. Measured files / KB per dir:

| dir | ref | port |
| --- | --- | --- |
| `core` | 49 / 3,184 + 3,444 | 49 / 3,336 + 3,408 |
| `hash` | 32 / 2,892 + 3,020 | 32 / 2,336 + 2,388 |
| `named` | 56 / 1,912 + 2,060 | 56 / 1,988 + 2,024 |
| `typing` | 26 / 796 + 888 | 26 / 1,364 + 1,380 |
| `menu` | 14 / 440 + 432 | 14 / 788 + 804 |
| `bar` | 5 / 852 + 984 | 5 / 800 + 816 |
| `kf` | 25 / dark 656 | 25 / dark 1,232 |
| `core2` | 13 / 540 + 528 | — |
| `paths` | — | 28 / 2,012 + 2,060 |

(`light + dark` in that order.) The port dirs are larger for the same file count because the port
DOM carries the `header.app-header` subtree and the seeded drawer rows (§9.5.1), so its projections and
screenshots are bigger, not because extra passes ran.

New file kinds the pair adds on top of §8.2's list:

* `*-geometry.json` — the `geometry.py` digest of each raw dump (the projections carry no rects, so
  this is what backs the §9.4 container table).
* `{light,dark}-menu/`, `port-{light,dark}-menu/` — the single-target `namedSel` leg of §9.5.
* `port-{light,dark}-paths/` — the port-only path-form settings walk of §9.6.
* `pixdiff/<label>-<slug>-<theme>-t<tol>.json` — the 16 differ reports of §9.7 (the `-diff.png` files
  they name are 5 MB each and stay in `/tmp/cs2-pixdiff/`).
* `pairs/` — the 14 §10 legs: `<surface>-<theme>.json` (the `compare-chat-dom.py` output, verbatim),
  `<surface>-<theme>.txt` (its printed leg), `<surface>-<theme>-pixel.json` (the
  `compare-objects-plane-pixels.py` report), `<surface>-<theme>-diff.png` (35–75 KB each, unlike the
  5 MB §9.7 diffs, so they are tracked), plus `index.json` (all legs + totals + the tolerance block),
  `classification.json` (the shell-inset / anim-phase / offscreen / structural buckets) and
  `pair-run.log` (28 `RC=0` markers + `PAIRS_DONE`).
* `pairs-settings/` — the 12 §10.1 legs (`<screen>-<theme>.json` with its `rootScope` block, `.txt`,
  `-pixel.json`, the rerun log). The `-diff.png` files there are ~220 KB each and stay in
  `/tmp/cs2-pairs-settings/` — the reports name the numbers.

### 8.2 Reference-half inventory

The Phase-1 staging (reference half only) was 317 files / 19,568 KB; the numbers below are that pass,
kept because they identify what each file kind is — §8.1 has the current counts, which are higher.
317 files, 19,568 KB under `artifacts/`, one directory per theme × pass label. Measured per dir:
`core` 44 files (2,976 light / 3,220 dark KB), `core2` 13 (540 / 528), `hash` 31 (2,920 / 3,036),
`bar` 5 (872 / 1,000), `named` 54 (1,872 / 2,012), `kf` 23 (dark only, 592). The click-driven tab
walk (`label=tabs`) is deliberately not staged — see the note at the end of this section.

* `<slug>-<theme>-main.json` — the §3 projection written by `project-dom.py` (depth 8; the two
  `#tools` dumps are projected at depth 4 because depth 8 yields 9.8 MB).
* `<slug>-<theme>.png` — settled page; `<slug>-load<ms>-<theme>.png` — the §3.3 window (only the
  `/chat` and thread routes are tracked); `<slug>-typing-<theme>.png`;
  `<slug>-<name>-hover-<theme>.png` — the §5 clip crops. Every tracked screenshot, on this branch and
  in `rust/parity/chat/port/{light,dark}/`, measures **2880 × 1800** in its PNG header (1440 × 900 CSS
  at DPR 2), so the two halves are pixel-comparable without rescaling.
* `<slug>-states-<theme>.json` (index pass), `<slug>-named-<theme>.json` (selector pass),
  `<slug>-targets-<theme>.json`, `<slug>-wire-<theme>.json`, `<slug>-typing-<theme>.json`,
  `summary-<theme>-<label>.json`.
* `artifacts/<theme>-bar/tabs-<theme>.json` + `tab-hover-<theme>.json` + `tab-mcp-<theme>-main.json`
  carry §3.4, including the `after` pseudo-element block.
* `artifacts/dark-kf/*-keyframes-dark.json` carry §4.1 (`keyframeRulesTotal`, `animatingNow`,
  `wantedRules`).
* `artifacts/{light,dark}-core2/` carries only `summary`, `*-states`, `*-targets`, `*-wire` per route
  (the §7 tally input); its projections and screenshots duplicate the `core` run.

The earlier click-driven tab walk pass (`label=tabs`) is **not** tracked: all six of its
screenshots are byte-identical (297,702 B) and its six projections are the same MCP panel, i.e. the
synthetic clicks never changed the tab. That is why §3.4 is measured from the deep-link `hash`/`bar`
passes instead. Raw DOM dumps that do not project usefully (the two 11 MB `#settings_ai_tools`
DOMs) and the uncited load/tabs screenshots stayed outside the repository; regenerate them with the
commands in §0. `*-wire-*.json` contains request URLs and operation names only — no auth headers.

## 9. The port half, and the two-sided pair

This section is the second half of #201: the same instrument (`capture-ai-ref.mjs`, now with
`side=port`), run against this branch's own bundle, so every number below has a reference twin in
§§2–5 measured through the same code path.

### 9.0 How the port half was produced

`sh rust/parity/chat-surface-2/port-run.sh` (tracked) does the whole half:

1. `rust/tools/build-frontend.sh` builds this worktree's bundle (`BUILD_FRONTEND_RC=0`,
   `/tmp/cs2-build.log`).
2. The server binary is main's warm `rust/target/debug/nudge-server` — **this lane touches no server
   code**, so the binary is not this branch's; only the bundle under test is. It is served with
   `NODE_PORT=3041`, `NUDGE_FRONTEND_DIST=<worktree>/rust/crates/front-app/dist`,
   `SKIP_MIGRATIONS=true`, env from `/tmp/nudge-server.env`. 3040 is the coordinator gate mutex and is
   never bound; the canonical harness is never started.
3. Auth is a localStorage seed (`nudge.token`, `nudge.workspaceId`, `nudge.serverUrl`, `nudge.theme`),
   token minted by `rust/tools/mint-port-token.py` (prints lengths only: `token len 590`). The port
   token lives ~30 min, which is why the driver mints per theme — the first dark set run with a
   start-of-run token and its later routes silently fell back to `/settings/profile`
   (288 → 138 nodes); those dirs were deleted and re-captured.
4. Each pass echoes `CAPTURE_<theme>_<label>_RC=<n>` into its log; the light set
   (`/tmp/cs2-port-*.log`) and the re-run dark set (`/tmp/cs2-port-dark2.log`) are the verdict input.
   `paths` covers the five `/settings/ai/**` path forms; `typing` is the isolated composer leg.

The mutation guard stays enabled on the port too, which is what makes the §4 "no live run observable"
condition symmetric instead of an artefact of one half.

### 9.1 Route reach, node census, addressing (light unless noted)

| route | reference nodes/visible | port nodes/visible | what the pair shows |
| --- | --- | --- | --- |
| `/chat` | 239 / 215 | 288 / 210 | same 210-ish visible text, 49 more nodes in the port shell |
| `/chat/00000000-…` | 137 / 119 | 186 / 114 | the header-only thread shell exists on both; port +49 nodes, −5 visible |
| `/inbox` | lands `/chat` (239) | lands `/chat` (288) | redirect agrees |
| `/agents` | 153 / 139 | 200 / 132 | port renders a real list, reference an error panel (§3.5) |
| `/settings/ai` | 869 / 724 | 591 / 489 | reference panel is 278 nodes larger |
| `/settings/ai/models` | **1137 / 1091 = the 404 page** | 591 / 489 | addressing inversion, see below |

**The addressing model is inverted, and it is not a styling difference.** The reference deep-links
settings tabs by hash (`/settings/ai#models`) and answers the path form with its 404 surface; the port
registers the path form (`settings.rs:2788 AI_TABS` carries `/settings/ai/models|skills|tools|usage`
hrefs) and its hash forms land on the same component. Measured on the port `paths` pass: all five
routes — `/settings/ai`, `/models`, `/skills`, `/tools`, `/usage` — produce **591 nodes / 489 visible**
with byte-identical panel text (128 lines, identical), i.e. the path changes which tab is highlighted
and nothing else (`settings.rs:2749 leaf_tab_index`, `:3356 AiSettings` has 0 route reads or signals in
`:3356`–`:3560`). Consequence for the pair: the reference's `#mcp` panel and the port's `/tools`
panel are the only way to compare the same content, which is what §9.6 does.

### 9.2 Wire census on `/chat`

Reference 11 operations vs port 8.

* reference-only: `GetCurrentUser`, `GetPublicWorkspaceDataByDomain`, `FindMinimalMetadata`,
  `FindManyApplications`, `MyConnectedAccounts`, `GetAiChatUsage`,
  `GetAgentChatOpenThreadsSummary`, `FindOneWorkspaceMember`, `AggregateProbes`, `FindManyProbes`
* port-only: `AggregatePeople`, `FindAllViews`, `FindFieldsWidgetViews`, `FindManyCommandMenuItems`,
  `FindManyPeople`, `FindTableWidgetViews`, `PublicWorkspaceData`
* both: the anonymous query plus `OnEventSubscription`

The two operations §3.1 needed for the thread list and the usage ring
(`GetAgentChatOpenThreadsSummary`, `GetAiChatUsage`) have **0 hits across `front-app/src` and
`front-core/src`** — the port never asks, which is why its ring is pinned at 0 % and its thread list
is empty by construction rather than by data.

Blocked-mutation counts differ by an order of magnitude (reference 13 aborts / 2 distinct operations on
`/chat`, port 1 / 1) because the reference auto-attempts analytics and the port does not; nothing
reached either database.

### 9.3 Structure: what each side adds

Tag census on `/chat` (reference → port): `a 2→10`, `button 15→20`, `svg 19→31`, `path 41→82`,
`div 86→50`, `span 66→75`, `circle 2→3`, `input 2→1`, `nav 0→2`, `header 0→1`, `main 0→1`,
`kbd 0→1`, `title 0→1`, `script 0→2`. The port's extra `a`/`nav`/`header`/`main`/`kbd` come from the
shell (`layout.rs` drawer links, the `⌘K` hint), and its 49 extra `path` nodes are the ported icon set
drawn per instance.

Document extent: reference (1840, 900) vs port (1440, 900). The reference's extra 400 px is a parked
side panel (`aside` at `[1440, 0, 400×900]`); the port's `aside` is the left drawer
(`[0, 0, 220×900]`, `style.css:302` `.workspace-shell { grid-template-columns: 220px … }`, token
`--t-navigation-drawer-default-width: 220px` at `tokens-light.css:1046`).

`data-page-surface` — the anchor `project-dom.py` uses to isolate the product surface — exists on the
port's chat page only (`pages/chat.rs`); `grep -c data-page-surface crates/front-app/src/settings.rs`
= **0**, so on `/settings/ai/**` the port has no surface marker at all and the projection falls back
to the whole body.

### 9.4 The `/chat` interactive pool agrees on geometry

`maxTargets=12`, same instrument, same route. All twelve indices resolve to the same tag, label and
rect on both sides, e.g. `Create a workflow` `[609, 439, 149×32]`, the editor `div` 
`[472, 552, 718×24]`, `Fast` `[1116, 590, 42×24]`, `Send message` `[1166, 590, 24×24]`. The named
selector pass (§9.5) confirms it control by control: 15 of 19 named controls match to ≤1 px.

Two cloned controls are exact down to the hashed CSS modules:

* **progress ring** — `role=progressbar aria-valuenow="0" aria-valuetext="0%" data-progressing=""` at
  `[528, 594, 16×16]`, same `_root_14fj6_1 / _ring_14fj6_11 / _track_14fj6_20 / _indicator_14fj6_25`
  class family, indicator stroke `color(display-p3 0.276 0.384 0.837)`, track
  `color(srgb 0.880385 …)`, `strokeWidth 2px` (port: `pages/chat.rs:176-208`, `assets/chat.css:434-463`).
* **tier bars** — 5 bars of 3.2×8 from x 1124.5 to 1145.2, two at p3 0.4 and three at p3 0.8. The
  **active set is inverted**: the reference marks the two darker bars, the port's
  `chat-tier-bar--active` (`pages/chat.rs:211-221`) is applied to the three lighter ones.

### 9.5 Computed-style differences (named pass, light)

Rectangles (`ref → port`, px): identical except `nav-home` `[8, 96, 32×32] → [8, 48, 32×28]`,
`nav-settings` `[8, 130, 32×32] → [8, 78, 32×28]`, `nav-search` `[162, 11.5, 24×24]` both, and
`chip-record` y 438.22 → 439.22. The reference's rail rows are 32×32 at y 96/130; the port's
`drawer-tab` is `height: var(--t-spacing-7)` (28 px) with 2 px less radius (`borderRadius 8px → 4px`,
`assets/drawer-tabs.css:17`).

Transitions — **the one contract every chat control breaks**:

| control | reference | port |
| --- | --- | --- |
| `composer-add` / `-dictation` / `-context` / `-tier` / `-send` | `background / 0.1s / ease` | `all / 0s / ease` |
| `chip-workflow` / `chip-record` / `chip-what-i-can-do` | `background / 0.1s / ease` | `all / 0s / ease` |
| `header-home` | `background / 0.1s / ease` | `all / 0s / ease` |
| `header-command-menu` | `background / 0.1s / ease` at `[1404, 11.5, 24×24]` | selector unresolved in the light `named` run, **present at the identical rect in that side's `core` run** — see the note below |

| `composer-editor` / `greeting-h2` / `provider-banner` | `all / 0s` | `all / 0s` ✓ |
| `nav-search` / `nav-collapse` | `background / 0.1s / ease` | `background / 0.1s / ease` ✓ |
| `nav-home` / `nav-settings` | `background, color, gap / 0.15s, 0.15s, 0.3s` | same ✓ |

Recomputed for the dark `named` run: **the same 16 controls resolve on both halves in each theme, the
same 7 agree, and the same 9 differ with identical values in light and dark**
(`python3 -c` over `states.idle.style.transition*` of the two `_chat-named-<theme>.json` files). The gap
is theme-invariant, not a light-pass artifact.

So the gap is specific to the chat controls, not global: `chat.css` declares exactly **one**
`transition` (the ring's `stroke-dashoffset`, `assets/chat.css:462`) and `.app-icon-button`
(`assets/style.css:230-241`) has a `:hover` background with no transition, while the drawer tabs do
carry the reference's three-property transition (`assets/drawer-tabs.css:29-33`, pinned by
`front-app/src/main.rs:264-266`). Ten controls (the nine above plus `header-command-menu`, measured in
the `menu` leg below), one anchor family, no timing anywhere a chat control changes state. `chat.css`
also has **0 `animation:` declarations**, and `chat.rs` has **0 `create_signal` / 0 `on:` handlers** in
753 lines.

Other measured deltas: `composer-editor cursor: text → auto` (the reference styles the editor as a text
cursor, the port leaves `auto` — `assets/chat.css:395-402` styles the tiptap block without a cursor).
`greeting-h2` resolves on both sides at the same rect `[706.27, 388.78, 248.47×26.44]`, the reference's
emotion hash `sg0t78y` against the port's `chat-greeting`. `new-chat` and `header-close` resolve on
neither side (the reference renders "New chat" in a plain `div`, §5).

**`header-command-menu` is a route-scope gap, not an absent control.** The light port `named` run
reported the selector `[data-testid="page-header-side-panel-button"]` as `found: false`, and so did the
dark re-run with a fresh token. Both halves' `core` runs show why that is not a rendering gap: the
`named` order activates `header-home` at position 13, and by the time it reaches position 15 the app has
left `/chat` on **both** sides (reference idle url `/objects/probes?viewId=a95ab180-aeec-437f-b059-83eb2e95cec7`,
port `/objects/people`). On `/chat` the port renders the pair — `div.chat-side-panel-slot` carrying
`data-click-outside-id="page-header-side-panel-button"` and `button.chat-icon-button` with
`aria-label="Command Menu"` at `[1404, 11.5, 24×24]`, `visible: true`, under
`div.chat-actions < div.chat-header < div.chat-header-band < div.chat-column` (`pages/chat.rs:77-95`,
mounted at `:423`) — at the reference's exact rect.

Two legs settle it:

* `ONLY=menu` (`namedSel='header-command-menu=[data-testid="page-header-side-panel-button"]'`,
  `routes=/chat`, so nothing moves the page first) resolves on both halves and both themes:
  rect `[1404, 11.5, 24×24]` and icon colour p3 0.4 (light) / 0.702 (dark) and **3 svg shapes on each
  side** agree, while the transition is `background / 0.1s / ease` on the reference against
  `all / 0s / ease` on the port — the tenth member of the family above. `CAPTURE_{light,dark}_menu_RC=0`
  in `/tmp/cs2-port-menu2.log` and `/tmp/cs2-ref-menu2.log`.
* On the `/objects/...` route the **reference still resolves** the trigger (`found: true`, same rect,
  `background / 0.1s / ease`, 3 shapes, both themes) and the **port does not** (`found: false`, both
  themes, 2 fresh tokens each). The port mounts the trigger only inside the chat view
  (`pages/chat.rs:423` and `:485`), so the reference can open the AI panel from a record page and the
  port cannot. That is the open row, not "the button is missing".

### 9.5.1 Icon set with colours (both themes, `core` dump of `/chat`)

The census is identical in light and dark, so the icon inventory is theme-invariant on both halves:

| | reference | port |
| --- | --- | --- |
| `<svg>` nodes | 19 (17 distinct names) | 31 (22 distinct names) |
| names shared with the other side | 12 | 12 |
| names only this side renders | `chevron-right`, `layout-sidebar-left-collapse`, `number-123`, `tool` | `bell`, `sun`, `user`, `building-skyscraper`, `layout-dashboard`, `notes`, `target-arrow`, `file`, `checkbox`, `chevrons-left`, `pencil` |
| svgs hidden by `aria-hidden` | 14 of 19 (`span._icon_1tycy_223`, every icon inside a button) | 11 of 31 (`span.chat-button-icon`, `pages/chat.rs:99`/`:126`/`:163`/`:323`/`:372` — chat only) |
| visible and **not** hidden | 5 | 13 |
| laid out at `[0,0,0,0]` and not hidden | 0 | 7 (the `header.app-header` the port keeps mounted under `workspace-shell is-bare-view`) |

Paired by the labelled control that owns them (`python3 rust/parity/chat-surface-2/icon-pairs.py`), 12 of 15
comparable controls agree on glyph *and* hidden-state; three differ, and all three are the drawer. The
control rect and the svg rect are identical on both halves for all three — only the glyph and the
hidden-state differ, and the hidden difference is a **wrapper**: the reference puts every button icon
inside `button > span._content_1tycy_208 > span._icon_1tycy_223[aria-hidden=true] > span._icon_1qwl0_33 > svg`,
the port renders `button > svg` with no `aria-hidden` on any node in the subtree
(`python3 rust/parity/chat-surface-2/icon-wrapper.py light`):

| labelled control | reference | port | anchor |
| --- | --- | --- | --- |
| `button[Collapse sidebar]` `[188, 11.5, 24×24]`, svg `[193, 16.5, 14×14]` | `layout-sidebar-left-collapse`, 3 paths (`M4 6a2 2 0 0 1 2 -2h12a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2l0 -12`, `M9 4v16`, `M15 10l-2 2l2 2`), hidden | `chevrons-left`, 2 paths (`M11 7l-5 5l5 5`, `M17 7l-5 5l5 5`), **not** hidden | `front-app/src/layout.rs:1051-1054` |
| `button[Edit navigation]` `[186, 98, 24×24]`, svg `[191, 103, 14×14]` | `tool`, 1 path, hidden | `pencil`, 2 paths, **not** hidden | `layout.rs:1098-1099` |
| `button[Search]` `[162, 11.5, 24×24]`, svg `[167, 16.5, 14×14]`, 2 paths both sides | `search`, hidden | `search`, **not** hidden | `layout.rs:1043` |

The port also renders a *second* `Search` button at `[0, 0, 0, 0]` (#201-t's laid-out-zero header), so the
exposed-icon count double-counts that control.

The disclosure glyph is a structural gap, not a substitution: the reference's `chevron-right` sits at
`[76.69, 104, 12×12]` inside `div.section-title-container > div.s16oxxo6 > div.s1gro1wk`, and the port's
`div.drawer-section-label` at `[8, 96, 204×28]` (`layout.rs:1096-1100`) contains only the `"Workspace"`
span and the `Edit navigation` button — no disclosure control. No `chevron-right` svg exists anywhere in
the port's `/chat` dump (the only chevrons it renders there are `chevron-down` on the workspace switcher
and `chevrons-left` on the collapse button).

Reproduction note: these counts come from the **raw** `/chat` dumps
(`/tmp/cs2-<side>-<theme>-core/_chat-<theme>-dom.json`, 239 / 288 nodes), not from the tracked
projections — a projection keeps 73 nodes and only 2 of its svgs, so `grep chevron artifacts/**`
under-reports. Re-run the `core` leg of `ref-run.sh` / `port-run.sh` to regenerate the dumps.

The two substituted glyphs already exist in the port's table with the reference's exact class strings
(`front-ui/src/icons/generated.rs:19863` `layout-sidebar-left-collapse`, `:31175` `tool`) but have no
exported wrapper (`grep -oE 'pub fn Icon(Tool|LayoutSidebarLeftCollapse)\b' generated.rs` = 0 hits), and
`front-ui/src/icons.rs:112` takes `aria_hidden` (its absence is pinned by `icons/tests.rs:265-271`), so
both gaps are call-site facts, not missing capability. The remaining extras are data: the reference
workspace lists one object row (`number-123` at `[13,132]`), the port's seeded workspace lists seven.

Colour agreement is exact, not approximate: for the 16 controls that resolve on both halves,
`python3 rust/parity/chat-surface-2/icon-census.py <theme>` reports **15 of 16 identical on
`iconColor` + `iconFill` + `iconStroke` + shape count**, with `nav-collapse` the single DIFF (3 shapes vs
2 at the same colour), in each theme. The mechanism differs though — verbatim from
`python3 rust/parity/chat-surface-2/svg-subtree.py "Collapse sidebar"`, the reference's svg attributes are
`viewBox="0 0 24 24" fill="none" stroke="currentColor"` (the button colour cascades in), the port's are
`viewBox="0 0 24 24" fill="none" stroke="var(--t-font-color-secondary)"` (`layout.rs:1043`/`:1052`/`:1054`
pass `color=FONT_SECONDARY`), which is why the computed values agree only while the token and the button
colour agree: any `:hover`/`:disabled` button colour the reference inherits, the port ignores.


### 9.6 Settings tab strip (path form on the port, hash form on the reference)

Both sides: active tab colour p3 0.2, inactive p3 0.4, font-weight 500, strip height 40/36. Port
`nav` `[441, 48, 984×40]` with `a.settings-tab` widths 29.8 / 45.7 / 32.5 / 33.5 / 39.7 at y 50.5 and
`button.settings-tab-more` "+5 More" 56.1×36 at `[1035.5, 49.5]`; reference visible tabs 66 / 82 / 69 /
69 / 76 × 40 at y 48. Two measured gaps: the reference marks the active tab with **`data-active="true"`**
(the port has 0 such attributes anywhere — `grep -c data-active crates/front-app/src/settings.rs` = 0,
it uses the class `settings-tab-active` at `settings.rs:2233/:2417/:3089`, styled at
`assets/settings-leaf.css:281`), and every reference tab is ~2.2× wider than the port's at the same
font size, i.e. the port strips the horizontal padding (`padding: 0 var(--t-spacing-1_5)` family).

### 9.7 Pixel pairs

`sh rust/parity/chat-surface-2/pixel-diff.sh` (tracked) drives the repo's existing dependency-free
differ `rust/tools/compare-objects-plane-pixels.py`; both halves are 2880×1800 (1440×900 @ DPR 2) so
`sameSize` is true and no rescaling happens. No colour-space conversion is applied, which is why the
tolerance-2 leg is dominated by p3-vs-sRGB rendering of the *same* token colour:

| pair | tolerance 2 | tolerance 8 |
| --- | --- | --- |
| `/chat` light | 789,211 / 5,184,000 (15.224 %) | **15,616 (0.3012 %)** |
| `/chat/<uuid>` light | 788,469 (15.210 %) | **14,908 (0.2876 %)** |
| `/chat` light, after the 3-path typing probe | 815,425 (15.730 %) | **22,267 (0.4295 %)** |
| `/chat/<uuid>` light, typing | 788,469 (15.210 %) | 14,908 (0.2876 %) |
| `/chat` dark | 46,113 (0.890 %) | **22,263 (0.4295 %)** |
| `/chat/<uuid>` dark | 45,366 (0.875 %) | 21,561 (0.4159 %) |
| `/chat` dark, typing | 72,356 (1.396 %) | 48,445 (0.9345 %) |
| `/chat/<uuid>` dark, typing | 45,366 (0.875 %) | 21,561 (0.4159 %) |

16 legs, all `sameSize: true` at 2880×1800, `PIX_*_RC=0` for every leg and `PIXDIFF_DONE` in
`/tmp/cs2-pixdiff-all.log`. Two readings that matter more than the totals:

* **the thread-route typing pair is the thread-route idle pair** (788,469 / 14,908 light and
  45,366 / 21,561 dark, byte-for-byte the same counts): neither half has a composer on
  `/chat/<uuid>`, so the typed-text screenshot *is* the empty shell. That is the pair confirming §9.9's
  "no thread list, no composer there" on both sides, not a measurement accident.
* light is dominated by colour-space, dark is not (789 k vs 46 k at tolerance 2). The tolerance-8 figure
  is the one comparable with the batch-S leg (`/chat` light 15,234 px / 0.002939 after p3→sRGB,
  `UI_PARITY.md:11038` after the batch-AD merge shifted the file): 15,616 here, i.e. the same residual set,
  measured with a different instrument.
  Typing text adds ~6.6 k px in light (15,616 → 22,267) and ~26 k px in dark (22,263 → 48,445). It is
  not the string: both editors hold `probe` at the same rect `[472, 552, 718×24]` after the leg (§9.8),
  so the extra residual is state the reference enters and the port does not — the reference's editor
  class becomes `tiptap ProseMirror ProseMirror-focused`, the port's stays `tiptap ProseMirror`, because
  there is no editor behind it (`pages/chat.rs:252-262` is static markup;
  `grep -rn "tiptap\|prosemirror" crates/front-app/Cargo.toml crates/front-ui/Cargo.toml` = 0 hits).

Diff images are written to `/tmp/cs2-pixdiff/*-diff.png` (not tracked, 5 MB each); the JSON reports are
staged under `artifacts/pixdiff/`.

### 9.8 Composer content, three input paths

§4's proxy ("20 buttons before/after, zero deltas") could not distinguish *typing does not enable the
composer* from *the synthetic insert never reached the editor state*, so the typing probe now tries
three paths and records which one moved anything: `cdp-insertText`, `execCommand`, then per-character
`Input.dispatchKeyEvent`. It also reads the ProseMirror model through `pmViewDesc`.

Isolated leg (`ONLY=typing`, `type=1 maxTargets=0 routes=/chat,/chat/<uuid>`, fresh navigation, no
click-state in the way). Reference results measured 17:04:53 in `/tmp/cs2-ref-typing4.log`, port results
17:52 in `/tmp/cs2-port-tm.log`; all four `CAPTURE_{light,dark}_typing_RC=0` legs on each side landed, so
every bullet below is a pair:

| leg | reference | port |
| --- | --- | --- |
| `/chat` editor | resolves at `[472, 552, 718×24]`, class `tiptap ProseMirror` → `… ProseMirror-focused` | **same rect**, class stays `tiptap ProseMirror` (no focus class ever appears) |
| `/chat` probe text | `editorFinal.text = "probe"` | `editorFinal.text = "probe"` |
| `/chat` controls before → after | 15 → 15, **0 flips** | 20 → 20, **0 flips** |
| `usedPath` | `cdp-key-events/no-flip` | `cdp-key-events/no-flip` |
| `/chat/<uuid>` | `editor=null`, `usedPath=no-editor/no-flip`, 6 → 6 controls | `editor=null`, `usedPath=no-editor/no-flip`, 11 → 11 controls |
| `modelText` / `modelTextAfter` | `null`, both routes, both themes | `null`, both routes, both themes |

* the editor's computed box is a pair too (from the `named` pass, `composer-editor`, both themes):
  `13px / 16px line-height / 24px minHeight`, colour p3 0.2 (light) / 0.922 (dark),
  `borderRadius 0px`, `backgroundColor rgba(0, 0, 0, 0)`, rect `[471.5, 552.22, 718×24]` — identical on
  both halves, with the single `cursor: text → auto` delta recorded in §9.5.
* the idle disabled contract is a pair, not an assumption (`named` pass, `composer-send` /
  `composer-tier`, both themes, both halves): `Send message` `disabled=true`, `cursor=default`,
  `opacity=1`; `Fast` `disabled=true`, `cursor=not-allowed`, `opacity=0.5`.
* the path column reads `usedPath=cdp-key-events/no-flip` on both halves: insertText produced no flip,
  `execCommand` produced no flip, and the per-character `Input.dispatchKeyEvent` run — whose text
  (`probe`) is present in `editorFinal.text` on **both** sides, so the keystrokes landed in the DOM —
  also produced **no flip**.
* the thread route has no composer on either side: 6 labelled controls on the reference, 11 on the port
  (the extras are the laid-out-zero `header.app-header` buttons and the seeded drawer rows, §9.5.1), and
  the port's `ChatThreadView` (`pages/chat.rs:462-492`) renders an empty `.chat-thread-record`.
* `pmViewDesc` returned `null` on every attempt on both routes, both themes and **both halves**, so the
  model-vs-DOM question is not decidable with this instrument. What is decidable is that no input path
  changes any composer control's state on either side. Recorded as `modelText` / `modelTextAfter: null`,
  `usedPath`, `flipsFromBefore` in `*-typing-<theme>.json`.

**Why the port cannot flip, stated from source rather than inferred**: the composer is static markup —
`ChatComposer` (`pages/chat.rs:246-268`) emits `div.tiptap.ProseMirror[contenteditable=true][role=textbox]`
with a hard-coded `<p class="is-empty is-editor-empty">` and `<br class="ProseMirror-trailingBreak">`
(`:252-262`), and there is no editor dependency (`grep -rn "tiptap\|prosemirror" crates/front-app/Cargo.toml
crates/front-ui/Cargo.toml` = 0 hits). `contenteditable` lets the browser mutate the DOM, which is why
`probe` appears, but there is no document, no `handleFocus`, no transaction listener, and
`chat.rs:295/:301/:313/:320` write `disabled` as literals — so no keystroke can reach a state that would
enable `Send`. `assets/chat.css:395-402` styles the tiptap block visually only.


### 9.9 The run-queueing behaviour diff

The mandate asks what the user sees when a run is queued. Measured answer, both halves:

| affordance | reference (measured) | port (measured + anchor) |
| --- | --- | --- |
| queued-message list | not reachable: `AiChatQueuedMessages` returns null unless a thread has queued messages, and no thread exists (§4). Upstream declares a `Queued` header + count, collapse at 3, per-row `Remove queued message` | **no such component exists**: 0 matches for `queue`/`Queued` in `front-app/src/pages/chat.rs`; the only `Queued` in the frontend tier is `file_field.rs:191 FileUploadState::Queued` → the literal `"Waiting"` at `:617`, a different plane |
| streaming/shimmering answer | `shimmer-wave-s1mdoo3h` is loaded and applied to **nothing** on either chat route; `animatingNow` on `/chat` is only the two avatar eye spans | `assets/animations.css` ships 89 `@keyframes` including the same hashed names, and `chat.css` has **0 `animation:` declarations** → the keyframe library is present, nothing consumes it |
| disabled composer | `Send message` `disabled=true` / `Fast` `opacity 0.5, not-allowed`, unchanged by typing (§9.8) | `chat.rs:295/:301` (tier) and `:313/:320` (send) write the attributes as literals; with 0 signals in the file they cannot change. Pins `chat.rs:699-700` assert exactly that disabled state |
| spinner vs skeleton | hydration skeletons: 8 nodes at 2482 ms (light) / 14 at 1631 ms (dark) → 0 by 3500 ms on `/chat`; 0 at every sample on the thread route | `skel=0` at every sample on every route (both themes) — the port paints synchronously from the Leptos render, so there is no skeleton state to diff |
| progress indication | ring `aria-valuenow="0"` with a live `stroke-dashoffset` transition | same DOM, same 0 %, same rect (16×16 at `[528, 594]`) — but static: `chat.rs:22 CHAT_PROGRESS_RING_VALUE` is a fixed dash offset and no code writes it |

So the honest verdict is narrower than "the port is missing run queueing": **the reference's queued
state was never observable in this pair either** (same guard, same no-provider workspace), so no
two-sided pixel or style row for it can be written. What is two-sided and decided is the baseline the
queued UI would attach to: identical 12-control geometry, identical ring markup, and a port that has
no writer for any of it.

### 9.10 What the pair does NOT measure

* queued / running / finished run states (§4 blockers apply to both halves).
* any thread-list row, since neither workspace surfaces one to this session.
* `Send message` never leaves `disabled` on either side, so the affordance a queued run would attach to
  is not observable: the composer has no editor behind it on the port (§9.8) and the reference has no
  provider on this workspace (§4).
* the settings plane has pixel captures on both sides but no differ run (`core`/`hash`/`named`/`bar`
  legs cover `/settings/ai`, §10 pairs only the seven chat surfaces);
* `/agents` as a content comparison. The pair WAS run (§10, `agents` legs) and is not usable: the
  reference answers 153 nodes whose main region is the error card "Something went wrong / We could not
  load your Agents. Please try again later.", the port answers 200 nodes with a real list, so the 105
  deltas per theme measure an error boundary against a table, not two agents surfaces. The earlier
  claim in this section that "the port renders no `/agents` route" was wrong — the port serves it
  (§9.1), and it is the reference that fails to populate;
* theme runtime: `data-theme` is absent on both halves and `color-scheme` is `light light` /
  `normal normal`, so the dark pass is a **re-render with a different token set**, not the reference's
  live scheme toggle (see §2's `rootScheme: null` caveat).


## 10. Residual delta count per surface (the pair, differ-run)

Seven surfaces × two themes = 14 legs, one code path on both halves. Reproduce:

```sh
sh rust/parity/chat-surface-2/pair-diff.sh                 # PAIR_<surface>_<theme>_RC= / PIXPAIR_…_RC= / PAIRS_DONE
python3 rust/parity/chat-surface-2/pair-index.py           # PAIR_INDEX_LEGS=14 TOTAL_DELTA=294
python3 rust/parity/chat-surface-2/pair-classify.py        # CLASSIFY_LEGS=14 SHELL_INSET=84 … STRUCTURAL=192
```

Both comparators are the repo's, not new: `rust/parity/chat/compare-chat-dom.py` (pre-order align inside
`div[data-page-surface="main"]`, geometry tolerance 0.6 px, colour tolerance 2.0/channel with display-p3
normalised to sRGB) and `rust/tools/compare-objects-plane-pixels.py` (pixel tolerance 8). `pair-diff.sh`
maps each surface to its capture slug (the instrument slugifies the thread uuid, so the thread legs read
`chat_00000000_0000_4000_8000_000000000000-<theme>-dom.json`) and feeds the reference artifact and the port
artifact as the two arguments; `pair-classify.py` resolves each delta index back to the node on both sides
because the differ indexes by pre-order position, not by identity.

| surface | theme | nodes ref/port | deltas | shell-inset | anim-phase | offscreen | **structural** | differing px | ratio % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| chat | light | 134/134 | 8 | 6 | 2 | 0 | **0** | 15616 | 0.3012 |
| chat | dark | 134/134 | 8 | 6 | 2 | 0 | **0** | 22263 | 0.4295 |
| chat-thread | light | 32/32 | 7 | 6 | 0 | 1 | **0** | 14908 | 0.2876 |
| chat-thread | dark | 32/32 | 7 | 6 | 0 | 1 | **0** | 21561 | 0.4159 |
| inbox | light | 134/134 | 6 | 6 | 0 | 0 | **0** | 15052 | 0.2904 |
| inbox | dark | 134/134 | 8 | 6 | 2 | 0 | **0** | 22263 | 0.4295 |
| agents | light | 48/46 | 105 | 6 | 0 | 3 | **96** | 92546 | 1.7852 |
| agents | dark | 48/46 | 105 | 6 | 0 | 3 | **96** | 90945 | 1.7543 |
| chat-typing | light | 134/134 | 6 | 6 | 0 | 0 | **0** | 15052 | 0.2904 |
| chat-typing | dark | 134/134 | 8 | 6 | 2 | 0 | **0** | 22263 | 0.4295 |
| chat-thread-typing | light | 32/32 | 7 | 6 | 0 | 1 | **0** | 14908 | 0.2876 |
| chat-thread-typing | dark | 32/32 | 7 | 6 | 0 | 1 | **0** | 21561 | 0.4159 |
| chat-menu | light | 134/134 | 6 | 6 | 0 | 0 | **0** | 15052 | 0.2904 |
| chat-menu | dark | 134/134 | 6 | 6 | 0 | 0 | **0** | 21694 | 0.4185 |

Totals: 294 deltas over 14 legs = **84 shell-inset + 8 anim-phase + 10 offscreen + 192 structural**, and
all 192 structural live in the two `agents` legs. So on the six surfaces the reference actually renders —
new chat, thread route, inbox redirect, the typing pass, and the header command-menu — the structural
residual is **zero on both themes**: same node count, same tags, same text, same colours within 2.0/channel.

**shell-inset (6 per leg, 84 total) is one rule, not six findings.** Every leg's first three pre-order nodes
are the surface, the frame and the column, and each contributes a `width 1220px → 1219px` style delta plus a
`[220, 0, 1220, 900] → [221, 0, 1219, 900]` geometry delta. Cause: the port puts the drawer/main separator on
the *content* side — `front-app/assets/drawer-tabs.css:101-103` inside `@media (min-width: 769px)` (`:87`)
declares `.workspace-main { border-left: 1px solid var(--t-border-color-medium); }` while `:93-99` zeroes
the drawer's own right border. With `* { box-sizing: border-box }` (`assets/style.css:17`) the grid column is
still 1220 (`main.workspace-main` measures `[220, 0, 1220, 900]`), so the border eats 1 px of content and the
surface div — `front-app/src/pages/chat.rs:384` — lands at x 221 and 1219 wide. The reference draws its
separator on the drawer side: its drawer chain is `[0, 0, 220, 900]` (`div.sv8w7uw`, raw dump index 7) and
its `div[data-page-surface="main"]` (`div.s1fsgade`, index 100) is `[220, 0, 1220, 900]`. Effect: the port's
1 px line sits at 220–221 instead of 219–220 and every descendant inherits +1 x / −1 w.

**anim-phase (8) is capture timing, not a delta.** The four `chat`/`inbox`/`chat-typing` dark-and-light legs
whose 47/48 nodes differ carry `span._eye_15z29_2._leftEye_15z29_26` and `…_rightEye_15z29_3` at
`[813.7, 324.78, 40, 40]` on the reference vs `[810.5, 324.78, 40, 40]` on the port. Both sides emit the
identical generated-module class tokens, and in both chains the parent `span._root_1qqt5_1` is at
`[810.5, 324.78, 40, 40]` — identical. The reference was sampled mid-keyframe of the eye animation, the port
at rest. `keyframes=1` (§4.1) is the leg that decides the animation contract; the differ cannot.

**offscreen (10)** = the side-panel teleport anchor at `[1428, -9999, 0, 0]` (reference) vs
`[1440, -9999, 0, 0]` (port), 12 px apart at zero size in a parked position, plus the three zero-size nodes
in each agents leg. Visible in neither pixel pair; recorded so the reader knows it was not dropped.

**agents (96 structural per theme) is not a parity residual and must not be read as one.** The reference's
`/agents` main region is an error boundary — the dump carries `div "Something went wrong"` and
`div "We could not load your Agents. Please try again later."` at 153 nodes / 139 visible — while the port
renders a real 200-node agents page with an empty-state CTA. The buckets (32 `tag`, 45 `style`, 10
`attribute`, 3 `text`, 14 `geometry`, 1 `node-count`) therefore compare an error card to a table. Both
halves issued `FindManyAgents`; only `AddQueryToEventStream` was blocked by the read-only guard, and the
reference's failure is its own (§3.5), not the guard's. Deciding this pair needs an agent row in the
reference workspace, which the read-only constraint forbids creating → **unmeasured two-sided**, see the
`#201-y` row.

Pixel ratios reproduce §9.7 independently (`chat` light 15,616 differing px = 0.3012 %), and every chat leg
sits under 0.43 % while `agents` sits at 1.78 % — the same conclusion the buckets give from the other side.

### 10.1 The AI-settings plane, paired with a documented root substitution

The coordinator's list includes the settings screens, and `pair-diff.sh` cannot cover them: the
comparator roots both halves at `div[data-page-surface="main"]`, the reference's settings pages carry it
(`div.s1fsgade`, `[220, 0, 1220, 900]`) and the port's carry **no `data-page-surface` attribute at all**
(row #201-e). `pair-settings.py` therefore imports the comparator, replaces its `subtree()` with a
version that falls back to the page's `<main>` element, and stamps the substitution into every report
under `rootScope` so the reader can see which legs were rooted by marker and which by fallback.

Run `python3 rust/parity/chat-surface-2/pair-settings.py` → 12 `SETTINGS_PAIR_*_RC=0`, 12
`SETTINGS_PIX_*_RC=0`, `SETTINGS_PAIR_LEGS=12`, `SETTINGS_PAIRS_DONE`.

| screen | theme | subtree ref/port | deltas | attribute | geometry | node-count | style | tag | text | differing px | ratio % |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mcp | light | 603/438 | 1249 | 50 | 115 | 1 | 719 | 323 | 41 | 441386 | 8.5144 |
| mcp | dark | 603/438 | 1249 | 50 | 115 | 1 | 719 | 323 | 41 | 332386 | 6.4118 |
| overview | light | 603/438 | 1249 | 50 | 115 | 1 | 719 | 323 | 41 | 441386 | 8.5144 |
| overview | dark | 603/438 | 1249 | 50 | 115 | 1 | 719 | 323 | 41 | 332386 | 6.4118 |
| models | light | 350/438 | 913 | 22 | 88 | 1 | 504 | 262 | 36 | 466951 | 9.0075 |
| models | dark | 350/438 | 914 | 22 | 88 | 1 | 505 | 262 | 36 | 342082 | 6.5988 |
| skills | light | 210/438 | 449 | 13 | 43 | 1 | 208 | 167 | 17 | 444353 | 8.5716 |
| skills | dark | 210/438 | 449 | 13 | 43 | 1 | 208 | 167 | 17 | 301043 | 5.8072 |
| tools | light | 9193/438 | 1126 | 63 | 117 | 1 | 586 | 321 | 38 | 514739 | 9.9294 |
| tools | dark | 9193/438 | 1126 | 63 | 117 | 1 | 586 | 321 | 38 | 361804 | 6.9792 |
| usage | light | 194/438 | 381 | 9 | 38 | 1 | 167 | 156 | 10 | 453463 | 8.7474 |
| usage | dark | 194/438 | 381 | 9 | 38 | 1 | 167 | 156 | 10 | 298441 | 5.7570 |

**10,735 deltas over 12 legs — and, unlike the chat plane, none of it collapses into one rule.** Three
readings carry the result:

* **The port has one settings panel, the reference has five.** Every port screen is
  438 nodes with identical `Quick install / Manual configuration / Other clients` headings, on both the
  hash and the path form (§9.6, `settings.rs:2749 leaf_tab_index`, 0 route reads in `AiSettings`); the
  reference screen subtree changes with the hash — 603 (`#mcp`), 350 (`#models`), 210 (`#skills`),
  9,193 (`#tools`), 194 (`#usage`). So the residual here is a content gap, not a styling gap, and rows
  #201-h (addressing) and #201-e (no surface marker) are its preconditions.
* **`#overview` and `#mcp` are the same page on the reference.** Byte-different dumps, identical tallies
  (603/1249/441386/332386) and the same three headings, i.e. an unrecognised hash falls back to the
  install panel. Measured, not inferred: `sha256` of the two dumps differs (`f3c7d916…` vs `6e46257f…`,
  which is the recorded url), while the compared trees do not.
* **Positional alignment degrades where the counts diverge hard.** `tools` (9,193 vs 438) and `mcp`
  (603 vs 438) exceed the port's subtree length, so past index 438 the comparator compares nothing; the
  delta counts there are a floor on the difference, and the pixel leg is the honest read (6.98 % light on
  `tools`, 8.51 % on `mcp`).

Comparator change required by these legs: `rust/parity/chat/compare-chat-dom.py::to_rgb` crashed on
CSS Color 4 slash syntax (`color(display-p3 … / 0.5)`, `rgb(0 0 0 / 50%)`) — `parts[3]` was the `/`, so
`float("/")` raised `ValueError: could not convert string to float: '/'` the moment a settings node
carried one. It now splits on `/` and accepts `%` alpha on both channels. This is a shared instrument
(§9.7, #235), so it was regression-checked before use: re-running the `chat` light leg produced
`delta_count` 8, the same `by_kind`, and a **byte-equal `deltas` list** against the staged
`artifacts/pairs/chat-light.json` — no previously recorded leg changes, because the fixed branches only
fire on inputs that used to raise.

## 11. The run-queueing pair at the contract level

The DOM states stay unobservable on both halves (§4, §9.9), but the *contract* is decidable two-sided
without a live run, and it splits cleanly: the port implements the queue on the server and has no consumer
for it in the frontend tier; the reference has the whole UI tier and reaches it through one response field.

Reference, `twenty-2610/packages/twenty-front/src/modules/ai/` (file:line read from the local source tree):

| behaviour | anchor |
| --- | --- |
| the queued list is mounted inside the chat tab | `components/AiChatTab.tsx:18` (import), `:82` `<AiChatQueuedMessages />` |
| nothing renders unless the thread has queued rows | `components/AiChatQueuedMessages.tsx:53` `if (!isDefined(threadId) \|\| !isNonEmptyArray(aiChatQueuedMessages)) return null` |
| collapse at three, with a remaining count | `components/AiChatQueuedMessageList.tsx:17` `COLLAPSED_QUEUED_MESSAGE_COUNT = 3`, `:105` `remainingCount`, `:108` `messages.slice(0, 3)` |
| an accessible group named "Queued messages" with a "Queued" header | `:111` `aria-label={t\`Queued messages\`}`, `:119` `{t\`Queued\`}` |
| per-row removal, only where allowed | `:155` `aria-label={t\`Remove queued message\`}`, gated by `utils/isAiChatQueuedMessageRemovable.ts:12-30` (read-only ⇒ false; inbox flag off ⇒ any own row; else ownership) and `hooks/useDeleteQueuedMessage.ts` → `graphql/mutations/deleteQueuedChatMessage.ts:3` |
| the queue is fed from the send response | `hooks/useAiChat.ts:259` `data?.sendChatMessage.queued \|\| …`, `:302` `if (data?.sendChatMessage.queued)` (optimistic row is promoted, no stream opened) |
| and cleared per thread on subscription teardown | `hooks/useAiChatSubscription.ts:88-89` `aiChatQueuedMessagesFamilyState.atomFamily(familyKey)`, `:366` `store.set(queuedMessagesAtom, [])` |
| the composer gate is separate from the queue | `hooks/useCanSendAiChatMessage.ts:6-12` (`aiModels.length > 0 \|\| IS_AI_CHAT_INBOX_ENABLED`), read at `components/AiChatEditorSection.tsx:155` |
| state owner | `states/aiChatQueuedMessagesFamilyState.ts` (thread-keyed) |

Port, `rust/crates/server/src/` (server side, complete and pinned):

| behaviour | anchor |
| --- | --- |
| the response field the UI keys off | `ai/chat.rs:285-299` `send_result(… queued …)` emits `"queued"`; `metadata/api/selection.rs:2354-2364` declares `SendChatMessageResult = [mentionedParticipantWorkspaceMemberIds, messageId, queued, recipientParticipantWorkspaceMemberIds, streamId]` |
| a send that cannot claim the thread is written to the queue instead of run | `ai/chat.rs:1433` `turns::has_queued_messages`, `:1437` and `:161`-region call `write_queued_message` (`:886`, → `turns::insert_queued_message` at `:892`) |
| promotion order | `ai/chat.rs:986` `turns::oldest_queued_message`, `:1005` `turns::promote_queued_message` — FIFO by age |
| pinned, not aspirational | `ai/chat.rs:2181` `object["queued"] == json!(true)`, `:2191-2195` an unqueued send reports the live stream and no flag, `:2962-3023` `a_send_that_cannot_claim_the_thread_stays_queued` asserts `queued == true`, "a queued message reports no stream of its own", "the queued send writes exactly its own message row", "a queued message waits without opening a turn", "the queued send leaves the foreign claim untouched" |

Port, `rust/crates/front-app/src/` (frontend side, empty):

* `grep -niE "queue" pages/chat.rs` → **0 matches** in 753 lines.
* `sendChatMessage` / `SendChatMessage` → **0 matches in the whole `front-app/src` tree**; the only `Queued`
  in this tier is `file_field.rs:191 FileUploadState::Queued` → `"Waiting"` at `:617`, a different plane.
* `pages/chat.rs` has 0 `create_signal`, 0 `Signal`, 0 `on:` handlers (verified with
  `grep -cE '(^|[^a-zA-Z_])on:[a-z]'` → 0; a plain `on:` grep hits 4 `icon: &'static str` parameter lines).
  So the page never issues the request whose response carries `queued`, and has no state to render a
  queued row into.

Verdict, stated as the measurement supports it: **the port has no run-queueing UI at any tier of the
frontend, and the queue it does have (`ai/chat.rs:886-1005`) is unreachable from the browser because the
chat page issues no send.** The reference's queued affordances are proven to exist by source, not by
capture — this pair has no reference pixel for "queued" on either theme. What is decided two-sided is the
surface the queued UI would attach to: identical 134-node structure, identical 40 px avatar geometry, the
same progress ring markup, and no writer on the port. Rows #201-a (composer disabled), #201-z (the queueing
contract) and §9.9 carry this; no parity is claimed for the queued state itself.

## 12. The composer becomes a state surface (implementation leg, 2026-12-04)

§9.8, §9.9 and §11 are the measurements of the **before** state and stay as written: the routed rows
(#201-w, #201-j, #201-k, #201-i, #201-p) asked for implementation, not another capture. This section
records what the port now renders, how each behaviour is pinned, what the flip suite proved, and the
legs that are still ceilings rather than gaps.

### 12.1 The port side, with anchors

All anchors are `rust/crates/front-app/src/pages/chat.rs` unless a file is named.

| behaviour | anchor |
| --- | --- |
| the editor is a focusable contenteditable region carrying the reference's own classes | `:475` `class=move \|\| editor_class(focused.get())`, `:477` `contenteditable="true"`, `:29` `CHAT_EDITOR_CLASS = "tiptap ProseMirror"`, `:30` `CHAT_EDITOR_FOCUS_CLASS = "ProseMirror-focused"` |
| the focus state is observable, not implied | `:480` `on:focus`, `:481` `on:blur`, `editor_class` at `:60`; `assets/chat.css:414` `.chat-composer-editor .ProseMirror-focused { outline: none; }` |
| the placeholder is the reference's markup pair | `:496` `data-placeholder=move \|\| is_empty().then_some(…)`, `:499` the `ProseMirror-trailingBreak` `<br>`, `:31` `CHAT_PLACEHOLDER_CLASSES`, `:68` `placeholder_class`; `assets/chat.css:422` the `p.is-editor-empty:first-of-type::before` block |
| typed text reaches the gate | `:482` `on:input` → `editor_text(&event)` → `draft.set(…)`; the gate is `composer_controls` at `:72`, whose expression is the reference's `!canSendAiChatMessage \|\| aiChatInputIsEmpty \|\| aiChatIsLoading` with `canSendAiChatMessage = aiModels.length > 0 \|\| isAiChatInboxEnabled` (`useCanSendAiChatMessage.ts:12`, read at `AiChatEditorSection.tsx:155`; the button itself is `SendMessageButton.tsx:78`) |
| Enter sends, Shift+Enter does not | `:56` `enter_is_send`, bound at `:487`; the reference dispatches the send path on Enter with no run-state check (`useAiChatEditor.ts:68-89`) |
| a send routes on run state | `:88` `send_route` → `Blocked` / `Queue` / `Run`; the tier gate is `:84` `tier_is_disabled` (the reference gates `Fast` on `aiModels.length === 0`, `AiChatComposerActionsRow.tsx:47-52`) |
| disabled is published as state, on both buttons | `:533` / `:551` `data-disabled=move \|\| …_disabled().then_some("")`, `:539` / `:558` the matching `disabled`, `:559` `on:click=move \|\| submit()` |
| the queued list exists in this tier | `:348` `ChatQueuedRuns`, mounted at `:400` with `aria-label="Queued messages"`; `:98` `queued_visible_count` (collapse at `:37` `CHAT_QUEUED_COLLAPSED_COUNT = 3`), `:106` `queued_toggle` ("{n} more" / `:35` `CHAT_QUEUED_SHOW_LESS`), `:34` `CHAT_QUEUED_REMOVE_LABEL`, `:36` the items id the toggle controls; styles at `assets/chat.css:450-520` |

### 12.2 Why the attribute reads as `disabled=""` and not `disabled`

Measured with a throwaway test rendered through the same `html(\|\| …)` path the pins use, then deleted:

- `disabled=move \|\| flag.get()` (a reactive bool) serialises as a **valueless** `disabled`.
  `rendered_nodes` keeps attribute values in a map (`front-app/src/rendered_dom.rs:86-94`), so a
  valueless attribute reads as absent to a pin asserting `Some("…")` — the DOM evidence for the state
  silently disappears even though the browser sees it.
- `disabled=move \|\| flag.get().then_some("")` serialises as `disabled=""` — still reactive, and visible.
- `attr:data-disabled=move \|\| …` **leaks the `attr:` prefix into the rendered name**. The bare
  hyphenated form `data-disabled=move \|\| …` is the one that renders `data-disabled=""`.
- `attr:disabled=…` does not parse (rustc: `expected one of … found ':'`).

The consequence for the pair: the reference publishes both `disabled` and `data-disabled` on the
composer buttons, and the port now does too, with the same empty values.

### 12.3 Pins and the flip suite

`sh rust/parity/chat-surface-2/flip-composer.sh` (`LOG=/tmp/cs2-flip.log`), ten legs, one pin each, each
leg rewriting exactly one expression in `chat.rs` or one selector in `chat.css`. Read from
`/tmp/cs2-flip3-driver.log`; every `summary=` field shows `1 passed` / `1 failed` so a leg cannot pass
by matching zero tests (the first pass of this suite used `--exact` with a bare function name, matched
`0 passed; 510 filtered out`, and reported rc 0 for all ten legs).

| leg | flip | pin | FLIP rc | RESTORE rc |
| --- | --- | --- | --- | --- |
| 1 | `send_disabled` forced to `true` | `:1024` `the_composer_gate_reproduces_the_reference_send_conditions` | 101 | 0 |
| 2 | Shift dropped from the Enter test | `:1047` `enter_sends_and_shift_enter_falls_through_to_the_editor` | 101 | 0 |
| 3 | focus class removed from `editor_class` | `:1056` `the_editor_carries_the_reference_focus_and_placeholder_states` | 101 | 0 |
| 4 | the `is_running` arm removed from `send_route` | `:1067` `the_composer_routes_a_send_by_run_state` | 101 | 0 |
| 5 | collapse count 3 → 4 | `:1113` `the_queued_list_collapses_at_three_and_labels_its_toggle` | 101 | 0 |
| 6 | remove-label text changed | `:1151` `the_queued_list_renders_the_reference_controls` | 101 | 0 |
| 7 | one reactive `disabled` replaced by a literal | `:1079` `the_queueing_contract_is_bound_to_state_not_written_as_literals` | 101 | 0 |
| 8 | `.chat-icon-button--send[data-disabled]` selector renamed | `:965` `the_chat_stylesheet_carries_the_measured_geometry` | 101 | 0 |
| 9 | `.chat-icon-button[data-disabled]` selector renamed | `:965` the same pin | 101 | 0 |
| 10 | placeholder `:first-of-type` → `:first-child` | `:965` the same pin | 101 | 0 |

Leg 6 read **0** on the first pass because the pin compared the rendered `aria-label` against
`CHAT_QUEUED_REMOVE_LABEL`, the same constant the leg rewrites — a tautology, not evidence. It now
compares against the reference's literal string (`AiChatQueuedMessageList.tsx:155`) and asserts the
constant separately, which is what makes the leg bite. No compile error entered any leg: `grep -c
"could not compile" /tmp/cs2-flip3.log` → 0, and the nine `^error` lines in that log are all
`error: test failed`.

### 12.4 The buttons' state appearance came from the stylesheet, not the live page

The reference's composer buttons are styled by vanilla-extract classes (`_button_1tycy_1`,
`_button_1qwl0_1`, `_button_k3e4y_1`) whose rules sit **inside nested `@layer` blocks**. The instrument's
first stylesheet walk skipped them (`rule.type !== 1` on a layer group), so the `send` and `tier` rule
buckets came back empty; `capture-ai-ref.mjs` now flattens nested groups before matching, and the
buckets are recorded per theme in `artifacts/<theme>-rules/composer-buttons-<theme>.json`.

What the reference actually declares for the disabled state:

```css
._button_1tycy_1[data-disabled] { cursor: not-allowed; opacity: 0.5; }
._button_1qwl0_1[data-shape="round"][data-variant="solid"][data-color="accent"][data-disabled] {
  --tw-button-background: var(--t-background-quaternary);
  --tw-button-color: var(--t-font-color-tertiary); cursor: default; opacity: 1;
}
._button_1tycy_1:focus-visible { outline: 2px solid var(--t-color-blue); outline-offset: 1px; }
```

so the Send button (round, solid, accent) is **not** dimmed when disabled: the more specific rule wins,
and the measured computed style on both themes agrees with it — light `opacity 1, cursor default,
background color(display-p3 0.922 0.922 0.922), color color(display-p3 0.6 0.6 0.6)`, dark the same with
`background color(display-p3 0.133 0.133 0.133)` and `color color(display-p3 0.506 0.506 0.506)`. The
port's tokens produce those numbers exactly (`front-ui/theme/generated/tokens-light.css:98`
`--t-background-quaternary`, `:166` `--t-font-color-tertiary`), which is why `chat.css` now gates the
appearance on the attribute instead of painting it onto the class:

- `assets/chat.css:129` the `:focus-visible` ring,
- `assets/chat.css:133` the generic `[data-disabled]` rule (opacity 0.5, not-allowed) that the tier
  button lands on — measured tier computed style: light `opacity 0.5, cursor not-allowed, background
  rgba(0, 0, 0, 0), 42×24, radius 16px`,
- `assets/chat.css:137` the enabled send (the reference's accent/solid pair: `background:
  var(--t-color-blue)`, `color: #fff`),
- `assets/chat.css:144` the disabled send override.

**Ceiling, and it is a reference-side one:** the *enabled* appearance of `Send`/`Fast` is not reachable
live on the reference. No AI provider is configured on the parity workspace, so `canSendAiChatMessage`
stays false and the button keeps `data-disabled` through all three input paths (§9.8,
`flipsFromBefore=0`). The enabled rules above are therefore stylesheet evidence, not a captured computed
style, and no port pixel can be paired against them.

### 12.5 #201-i recorded as a dependency with its exact contract

Both operations were captured on the reference with the request bodies they actually sent
(`variables: {}`, `POST /metadata`), and are projected in
`artifacts/light-core/_chat-wire-light.json` (12 operations for `/chat`, these two among them):

```graphql
query GetAiChatUsage {
  aiChatUsage { limitValue consumedValue periodEnd kind __typename }
  aiChatUserCreditsUsage { limitValue consumedValue periodEnd __typename }
}
query GetAgentChatOpenThreadsSummary {
  agentChatOpenThreadsSummary {
    openThreadCount unreadOpenThreadCount needsInputThreadCount mentionThreadCount
    assignedToMeThreadCount assignedThreadCount unassignedThreadCount
    hasUnreadOpenThread hasUnreadMentionThread hasUnreadAssignedThread __typename
  }
}
```

Response shapes, from the reference introspection the repo already tracks
(`rust/parity/ai/upstream-contract-2026-12-03.json`, `operations[]`):

| root | return type | field types |
| --- | --- | --- |
| `aiChatUsage` | `AiChatUsage` (nullable) | `consumedValue: BigInt`, `kind: String!`, `limitValue: BigInt!`, `periodEnd: DateTime` |
| `aiChatUserCreditsUsage` | `AiChatUserCreditsUsage` (nullable) | `consumedValue: BigInt`, `limitValue: BigInt!`, `periodEnd: DateTime!` |
| `agentChatOpenThreadsSummary` | `AgentChatOpenThreadsSummary!` | `openThreadCount`/`unreadOpenThreadCount`/`needsInputThreadCount`/`mentionThreadCount`/`assignedToMeThreadCount`/`assignedThreadCount`/`unassignedThreadCount`: `Int!`; `hasUnreadOpenThread`/`hasUnreadMentionThread`/`hasUnreadAssignedThread`: `Boolean!` |

Port-side state of that dependency, measured rather than assumed:

- Both roots are already declared in the metadata plane: `metadata/api/selection.rs:4077`, `:4081`,
  `:4082` (query field → type), with the argument tables at `:4663`, `:4669-4670` and `:5600`, `:5613`.
- `GetAgentChatOpenThreadsSummary` **answers on the port today** (`parity/chat/port/roots-table.md:4` —
  `data{agentChatOpenThreadsSummary:{…nulls}}`), so its only missing piece is the caller.
- `GetAiChatUsage` as the reference authors it is **refused by the port's own engine rule**: two root
  fields in one operation → `errors[Operation "GetAiChatUsage" has more than one root field.
  code=GRAPHQL_VALIDATION_FAILED]` (`roots-table.md:3`). The rule lives at
  `metadata/api/graphql.rs:406` (`more_than_one_root_field`, called at `:283` and `:331`, message at
  `:411`); the server crate is outside this lane, so the choice — split the document into two
  single-root queries, or relax the rule — belongs to the metadata lane.
- What is left in the frontend tier is the caller: a query helper in `front-core` (the SSE/query layer
  at `front-core/src/sse.rs:254` is this lane's nearest neighbour but `front-core/**` is not owned
  here) plus the mount points in the composer (`ChatComposerBlock` at `:576`) and the drawer summary.
  Row #201-i therefore stays **OPEN with the contract recorded**, not closed.

### 12.6 Legs the pair still cannot decide

- **#201-p (queued / running / finished)** stays a two-sided ceiling, unchanged from §4 and §9.9: same
  `AddQueryToEventStream` guard on both halves, no provider, no thread with queued rows. The port now
  has the component, so the ceiling moved from "no UI" to "no live run to render into the UI".
- **Escape and arrow keys**: the pair has no reference measurement for them — the typing and `kf` passes
  record no Escape/Arrow binding on the reference editor. The `!enter_is_send("Escape")` and
  `!enter_is_send("ArrowUp")` cases in the pin at `:1047` are the port's own contract, not a paired
  observation, and are cited that way in the row.
- **Enabled-button appearance**: see §12.4 — stylesheet-only on the reference.
- **No editor dependency was added.** Every leg the brief lists (real input reaching the composer, an
  observable focus class, the caret/trailing-break markup, Enter vs Shift+Enter, the disabled contract)
  is satisfied by a native contenteditable region plus the reactive attributes above; nothing measured
  requires ProseMirror's document model, because the reference's observable difference was the class
  list and the attribute state, both of which the port now produces.

### 12.7 Claims elsewhere in this file that the implementation retired

§4, §9.8, §9.9 and §11 were written against the 753-line stub of `pages/chat.rs`. Three of their
measured greps no longer reproduce, and a reader who acts on them will be wrong about the current tree:

| claim (as written) | now |
| --- | --- |
| §11 / §9.9: `grep -niE "queue" pages/chat.rs` → **0 matches** | **72** matching lines in a 1235-line file (§12.1) |
| §11: `pages/chat.rs` has 0 `create_signal`, 0 `Signal`, 0 `on:` handlers | **12** `on:` bindings, **19** `RwSignal::new` sites |
| §9.9: "no such component exists" for the queued list; "the attributes are written as literals … they cannot change" | `ChatQueuedRuns` at `:348` renders the group; both buttons publish reactive `data-disabled` / `disabled` (§12.1) |
| §11 closing sentence: "the port implements the queue on the server and has **no consumer for it in the frontend tier**" | the frontend tier has the surface; what is still missing is the **caller** (the send request itself, §12.5) and any live run to fill the list (§12.6) |

`sendChatMessage` is still 0 requests from this page — that sentence holds, and it is why #201-k is
recorded as a ported surface rather than a closed parity row.

### 12.8 The port half re-captured against the bundle that contains the implementation

The bundle under test is `dist/nudge-front-app-9a2d5ff713dcfe3f_bg.wasm`, mtime 18:57 local, built by
`sh rust/parity/chat-surface-2/postmerge.sh` after the merge of `e0e61d74` (`FMT_RC=0`, `TEST_RC=0`,
`CLIPPY_RC=0`, `BUILD_RC=0`, `BUNDLE_DONE`). The instance was this lane's 3080 (`PORT_CAPTURE_DONE` in
`/tmp/cs2-port-final-1.log`), the instrument and the route order are the reference leg's, and a fresh
token is minted per theme (`token len 590`).

Light, `/chat`, the same three control points the reference leg used:

| measurement | port before | port after | reference |
| --- | --- | --- | --- |
| editor class at the typing snapshot | `tiptap ProseMirror` | `tiptap ProseMirror ProseMirror-focused` | `tiptap ProseMirror ProseMirror-focused` |
| editor class after the 3-path probe | `tiptap ProseMirror` | `tiptap ProseMirror ProseMirror-focused` | `tiptap ProseMirror ProseMirror-focused` |
| editor text held | `Parity probe, never sent` / `probe` | identical | identical |
| editor rect | `[472, 552, 718, 24]` | unchanged | `[472, 552, 718, 24]` |
| `usedPath` / `flipsFromBefore` | `cdp-key-events/no-flip` / 0 | unchanged | `cdp-key-events/no-flip` / 0 |
| idle composer DOM (comparator, `div[data-page-surface=main]` subtree) | — | 134 nodes, 6 deltas, all 6 already row #201-x | 134 nodes |

The `ProseMirror-focused` half is the leg §9.7 recorded as "focus state the port cannot enter", and it is
now entered through the same external input path the reference is driven with — no editor dependency, the
class comes from the `on:focus` / `on:blur` pair at `pages/chat.rs:480`/`:481` feeding
`editor_class()` at `:60`. The `flipsFromBefore=0` row did **not** move and cannot: it is the §12.4
reference-side ceiling (no provider ⇒ `canSendAiChatMessage` false), so both halves answer the same string
for the same reason. What changed underneath it is the mechanism — the attributes are signals
(`:533`/`:539`/`:551`/`:558`) and the appearance is gated on `[data-disabled]` (`assets/chat.css:133`,
`:144`), which legs 1/4/7/8/9 of §12.3 prove the pins notice.

The three composer buttons' computed appearance pairs property-for-property against the reference in the
`rules` leg, which reads the *disabled* state both halves can actually reach:

| button | properties compared | agreement |
| --- | --- | --- |
| `Send message` | backgroundColor `color(display-p3 0.922 0.922 0.922)`, color `…0.6 0.6 0.6`, opacity `1`, cursor `default`, radius `50%`, 24×24 | 7/7 |
| `Fast` | backgroundColor `rgba(0, 0, 0, 0)`, color `…0.6 0.6 0.6`, opacity `0.5`, cursor `not-allowed`, radius `16px`, 42×24 | 7/7 |
| `Add files, records or skills` | backgroundColor `rgba(0, 0, 0, 0)`, color `…0.4 0.4 0.4`, opacity `1`, cursor `pointer`, radius `16px`, 24×24 | 7/7 |

`artifacts/<theme>-rules/composer-buttons-<theme>.json` (ref) vs
`artifacts/port-<theme>-rules/composer-buttons-<theme>.json` (port) carry the rule lists behind those
numbers; `stage-artifacts.sh` now copies them, and `pair-diff.sh` pairs the idle `rules` dumps as the
`chat-idle` surface.

Idle node counts did **not** move: `/chat` is 288/210 and `/chat/<uuid>` is 186/114 before and after,
because the stub already emitted the same three editor nodes and `ChatQueuedRuns` contributes nothing to
an empty queue (pinned by `an_empty_queue_adds_nothing_to_the_composer_area`, `:1130`). The implementation
changes state behaviour and attribute mechanism, not the static shape — which is exactly why the typing
and rules legs, not the node census, are what #201-w and #201-j turn on.

