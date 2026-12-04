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

`project-dom.py <dump.json> <out.json> [depth]` reduces a raw dump to the `[data-page-surface="main"]`
subtree plus every `aria-*`/`data-testid`/animated node; the tracked artifacts are projections.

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
| `/chat/00000000-0000-4000-8000-000000000000` | same | 136 | 110–119 | 0 | `artifacts/{light,dark}-core/_chat_00000000_…png` |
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

Measured: 136 nodes, `[data-page-surface=main]` present, title "Twenty", body text ends at
`Untitled`. Structure: header band (48px) with `div.chat-thread-title`-equivalent text **`Untitled`**
at 238,15.5,49.33,16 in colour p3 **0.506** (dimmed) 13px/600, one header button (command menu) at
x=1404 — **no Home/Close pair** — then two zero-height bands and one empty content container
(`div.sg8pz2n` 1219×852). No `contenteditable`, no chips, no greeting, no banner, 0 skeleton nodes.
Screenshots: `artifacts/{light,dark}-core/_chat_00000000_…-{theme}.png`.

So for a thread that does not exist, the reference renders a header-only shell; the message list and
composer nodes are simply not created. The port's `ChatThreadView`
(`rust/crates/front-app/src/pages/chat.rs:462-492`) renders the same shape (title + empty bands) —
that pairing still needs the port-side capture to be recorded as matched.

### 3.3 Loading state (measured timings, both themes identical)

Samples taken from the navigation start; `at` is the nominal delay, `real` the measured elapsed time
(`real` runs ahead because each sample writes a screenshot).

| route | at 120 ms | at 400 ms | at 900 ms | at 1800 ms | at 3500 ms |
| --- | --- | --- | --- | --- | --- |
| `/chat` | 2 nodes, no surface | 2 | 2 (readyState complete at real 1329) | **216 nodes, surface true, 8 skeleton nodes, 1 spinner** | 238 nodes, **0 skeleton**, 1 spinner |
| `/chat/<uuid>` | 2 nodes | 2 | 2 | 136 nodes, surface true, 0 skeleton | 136 nodes |

Screenshots: `artifacts/{light,dark}-core/_chat-load{120,400,900,1800,3500}-{theme}.png` and the
thread-route equivalents. The skeleton window on `/chat` is the only transient the reference exposes
without a configured provider: hydration paints 8 elements matching
`[class*=skeleton i], [data-skeleton], [aria-busy=true]` between ~1.8 s and ~3.5 s, then the greeting,
chips, banner and composer replace them (`real` 2431 ms → 4223 ms on the thread route).

### 3.4 Settings → AI: tab bar and the five panels

Deep-link addressing (measured): the visible tab items are anchors with
`href=/settings/ai#mcp`, `#models`, `#skills`, `#tools`, `#usage`. There is **no `role=tab`, no
`aria-selected`, no `aria-current`** on any of them (`role` reads `link`, the implicit anchor role).
The reference renders the tab list **twice**: an off-screen measurement instance
(`button` elements at `y = -9951`) and the visible instance (`a` at `y = 48`).

Active/inactive computed style (selector `[data-page-surface="main"] a[href$="#<tab>"]`, from
`artifacts/{light,dark}-bar/tabs-{theme}.json`):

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

Panel content per tab (measured text head + tag census, light and dark byte-identical):

| tab | nodes (vis) | svg / path / a / button / input | distinguishing content |
| --- | --- | --- | --- |
| `#mcp` | 869 (724) | 52 / 157 / 32 / 13 / 2 | "Quick install" (ChatGPT official app, Claude preset link), "Manual configuration", an MCP client configuration code block (Monaco `textarea.inputarea`), "Other clients" (Cursor, VS Code, Goose, Replit Agent, LM Studio, Cline…) |
| `#models` | 610 (503) | 39 / 123 / 17 / 13 / 3 | "Models — Choose the default modes for people and agents"; rows "AI chat — Model used when you chat with Twenty — Fast", "Agents — Model agents use when they run on their own — Fast"; "Choose automatically — Twenty fills each level with the best model that…" |
| `#skills` | 470 (362) | 38 / 110 / 18 / 14 / 3 | header action **New Skill**; "Skills — Use filter to see existing skills or create your own"; table head `Name`, `App` |
| `#tools` | 9453 (8616) | 1121 / 2481 / 411 / 15 / 3 | header action **New Tool**; "Tools — Use filter to see existing tools or create your own"; rows `Activate Workflow Version`, `Add Page Layout Tab`, `Add Page Layout Widget`, `Assign Role To Workspace Member`, `Compute S…` — one icon per row (1121 svg), depth 8–13 relative to main |
| `#usage` | 454 (348) | 36 / 108 / 17 / 13 / 2 | "AI Usage — Organization — Track AI consumption across your workspace." + gating card "Organization feature — AI usage analytics is available with an Organization key." |
| `#overview` | 869 (724) | identical to `#mcp` | falls back — no OVERVIEW tab rendered |

The `#mcp` panel measured 747 nodes / 568 visible (light) and 846 / 673 (dark) in the `named` pass
versus 869 / 724 in the `hash` pass for the same URL; the difference is settle timing (the Monaco
block and the client list finish later), which is why the route census in §2 is taken from the `hash`
pass.

### 3.5 Agents surface — `/agents`

Measured 153 nodes / 139 visible, dark and light alike. Body text: `Agents`, `Create`, then
**"Something went wrong / We could not load your Agents. Please try again later."** The wire census
shows `FindManyAgents` did fire and `CreateOneAgent` was aborted ×2 (§1), so this error panel is a
guard-coupled observation, not a clean reference behaviour. Screenshots:
`artifacts/{light,dark}-core/_agents-{theme}.png`. What is usable as evidence is the error-state DOM
itself (its node structure and styles are in `artifacts/*-core/_agents-*-main.json`); the populated
agent list stays BLOCKED.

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
| skeleton during hydration | 8 skeleton nodes at ~1.8 s → 0 at ~3.5 s on `/chat` (§3.3) |
| assistant avatar idle motion | `animation: _defaultIdle_15z29_1 5.19s ease-in-out` on both eye spans (§3.1) |
| model-tier control in a locked state | `[aria-label="Fast"]`: `cursor: not-allowed`, colour p3 0.6 (light) / 0.506 (dark), font-weight 400, and **no delta in hover/focus/active** (§5) |
| queued list | not reachable: `AiChatQueuedMessages` returns `null` unless a thread with queued messages exists |

## 5. Behavioural state / icon colour table (selector pass)

Source: `artifacts/{light,dark}-named/*-named-{theme}.json`, produced by resolving one explicit
selector per control and sampling `idle → hover → focus → active` (300 ms per state, `Escape` +
pointer-away between controls). Deltas are against that control's own idle snapshot.
Clip screenshots are `artifacts/{light,dark}-named/_chat-<name>-hover-{theme}.png`.

`/chat`, light theme (dark values in brackets where they differ):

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
| `[data-page-surface="main"] a[href$="#mcp"]` (active tab, `#mcp` route) | colour p3 0.2 [0.922], fw 500, radius 12px, rect 66×40 | only `background-position-x` (0px → 2px); bg transparent | background-position resets, `activeElement` true | background-position resets, `activeElement` false | `all 0s` |
| `text:Configure other clients (4)` (`#mcp`) | colour p3 0.4, bg transparent, rect 88.125×24, `aria-expanded="false"` | bg p3 0 0 0/0.039 [**oklab(0.247795 …)**] | 0.039 + ring [0.059 + ring] | 0.039 [0.059], `activeElement` true | `background 0.1s ease` |
| `[data-status="error"]` (provider banner), `[data-page-surface="main"] h2` | §3.1 values | **no delta in any state** | none | none | banner `transition: height, min-height / 0.15s / ease`; h2 `all 0s` |


Three measured rules that the port has to match:

1. **Icon glyph colour does not change on hover/active for the composer and header controls** —
   only the background tint changes (0 → 0.039 → 0.078 for `data-emphasis=standard`,
   0.02 → 0.945 → 0.922 for the outline/ghost variants). Colour *does* change on the nav rail
   (0.6 → 0.2) because those items animate `color` as well as `background`.
2. Focus is expressed as an outline (`2px solid p3 0.276 0.384 0.837`), not a box-shadow;
   `boxShadow` stayed `none` throughout.
3. Disabled controls (`Fast`, `Send message`) produce **zero** measurable state delta in either theme.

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
| 6 | `front-app/src/pages/chat.rs` + `assets/chat.css` — no `skeleton`/`shimmer` identifiers anywhere in either file | §3.3: 8 skeleton nodes painted 1.8–3.5 s on `/chat`; upstream declares `AiChatSkeletonLoader` (one 20px line, `mdRound`) and `ShimmeringText` (`shimmer-wave 1s infinite linear`, gradient light→primary→light, `background-size: 200% 100%`, reduced-motion off) | no loading/skeleton contract on the chat plane |
| 7 | `front-app/src/pages/chat.rs:462-492` (`ChatThreadView`) | §3.2: 136 nodes, `Untitled` at colour p3 0.506 13px/600, single command-menu button, empty 1219×852 content container, no composer | shape agrees; awaiting the port capture to record the pair |
| 8 | `front-app/src/app.rs:320-327` (`/settings/*rest`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`) | §2: reference `/inbox` redirects to `/chat`; `/agents` renders a list surface whose populated state was not observable | routes exist; the `/inbox` redirect target and the agents error/list pair need measuring |
| 9 | wire: `front-app/src/pages/chat.rs` and `front-core` call sites | §1: reference `/chat` issues `GetAiChatUsage`, `GetAgentChatOpenThreadsSummary`, `OnEventSubscription`, `FindManyProbes`, `AggregateProbes` (12 ops); `/agents` adds `FindManyAgents` | op-by-op comparison is a port-side task |

## 7. Caveats on the numbers above

* **Index-driven state sampling drifts.** The `active` leg performs a real mouse press; on the
  reference that opens menus/popovers, which grows the interactive pool and moved later targets
  (`/chat` index pass: 1 exact + 2 loose matches out of 12, 9 `no-live-match`). The fix landed in this
  leg — `Escape` + pointer-away after every press, and the selector pass (§5) that resolves each
  control by explicit selector instead of an ordinal. The `core2` re-runs use the patched loop.
* The selector pass presses real controls, so client-side view state shifts during a pass (e.g.
  `button[aria-label="Collapse sidebar"]` toggles the nav rail, so the light pass measured the rail
  controls at 32×32 while the dark pass measured them at 24×28). Per-state `url` and `nav` fields are
  recorded in each artifact so a navigation is visible in the data; nothing in the reference database
  changed (§1).
* Which named selectors resolve is itself evidence of surface composition: on `/chat` the composer,
  greeting, chips and banner are all found (plus `Home`/`Close` in the header band); on
  `/chat/<uuid>` **none** of them are — only the command-menu button in the header band and the five
  nav-rail buttons; on `/settings/ai#mcp` the chat controls are absent again but `Close`
  (1372,11.5) + command-menu (1404,11.5) render, `Home` does not, and the tab bar resolves
  (`a[href$="#mcp"]` at 642,48,66,40) alongside the panel's own
  `text:Configure other clients (4)` (787.5,701.78,88.125,24).
* Colours are `display-p3` as reported by Chrome on this display; comparing them against the port's
  sRGB CSS variables needs the same p3→sRGB conversion the existing compare tool applies.
* Screenshots are 1440×900 @ 2 device pixels; the clip captures are 2× scaled crops of one control.
* Reference access tokens expire in ~30 min; every pass logged in fresh rather than reusing a token.
  Credential and token values are never written into an artifact: the DOM dump redacts any
  `localStorage` key matching `/token/i`.

## 8. Tracked artifacts

268 files, 17 MB under `artifacts/`, one directory per theme × pass label
(`core`, `hash`, `bar`, `named`):

* `<slug>-<theme>-main.json` — the §3 projection written by `project-dom.py` (depth 8; the two
  `#tools` dumps are projected at depth 4 because depth 8 yields 9.8 MB).
* `<slug>-<theme>.png` — settled page; `<slug>-load<ms>-<theme>.png` — the §3.3 window (only the
  `/chat` and thread routes are tracked); `<slug>-typing-<theme>.png`;
  `<slug>-<name>-hover-<theme>.png` — the §5 clip crops.
* `<slug>-states-<theme>.json` (index pass), `<slug>-named-<theme>.json` (selector pass),
  `<slug>-targets-<theme>.json`, `<slug>-wire-<theme>.json`, `<slug>-typing-<theme>.json`,
  `summary-<theme>-<label>.json`.
* `artifacts/<theme>-bar/tabs-<theme>.json` + `tab-hover-<theme>.json` + `tab-mcp-<theme>-main.json`
  carry §3.4, including the `after` pseudo-element block.

The earlier click-driven tab walk pass (`label=tabs`) is **not** tracked: all six of its
screenshots are byte-identical (297,702 B) and its six projections are the same MCP panel, i.e. the
synthetic clicks never changed the tab. That is why §3.4 is measured from the deep-link `hash`/`bar`
passes instead. Raw DOM dumps that do not project usefully (the two 11 MB `#settings_ai_tools`
DOMs) and the uncited load/tabs screenshots stayed outside the repository; regenerate them with the
commands in §0. `*-wire-*.json` contains request URLs and operation names only — no auth headers.
