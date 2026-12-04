# chat-surface-2 — reference-half capture notes (ledger task #201)

Baseline branch: `feature/chat-surface-2` cut from main tip `d6e57e35`.
No `cargo` and no `rust/tools/test-workspace.sh` were run in this leg (port 3040 is the
batch gate mutex), so **nothing in this file is a two-sided result** — every number below is
a reference measurement. The port half needs a post-gate go-ahead because it requires a
fresh `nudge-server`/front-app build.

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
| 5 | `front-app/src/pages/chat.rs:8` `CHAT_NEW_TITLE = "New chat"` (and the element it renders into) | §3.1: the reference's "New chat" is a non-interactive `div` (233,15.5,59.14,16, 13px/600, colour 0.2/0.922) and the sidebar control is labelled **"New conversation"** | needs the port-side capture to see whether the port makes the title focusable/labelled differently |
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
