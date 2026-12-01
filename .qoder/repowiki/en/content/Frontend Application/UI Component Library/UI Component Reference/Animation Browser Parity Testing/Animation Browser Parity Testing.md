# Animation Browser Parity Testing

<cite>
**Referenced Files in This Document **
- [test-animation-browser.mjs](file://rust/tools/test-animation-browser.mjs)
- [animation-browser-checklist-2.61.0.md](file://rust/parity/ui/animation-browser-checklist-2.61.0.md)
- [animation-inventory-2.61.0.md](file://rust/parity/ui/animation-inventory-2.61.0.md)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [drawer-tabs.css](file://rust/crates/front-app/assets/drawer-tabs.css)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Layout and Navigation Surface](#layout-and-navigation-surface)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document explains the automated animation parity harness for comparing Nudge's Rust UI against Twenty CRM 2.61.0. The central executable is `rust/tools/test-animation-browser.mjs`. It builds and serves the Rust gallery through Trunk, launches headless Chrome via CDP, walks through the `/gallery` page interactions, and asserts both lifecycle behavior and computed styles.

Two companion markdown artifacts record the parity targets:
- `rust/parity/ui/animation-browser-checklist-2.61.0.md` defines how to collect evidence, what each interaction should do, and which Twenty 2.61.0 source lines back the expected values.
- `rust/parity/ui/animation-inventory-2.61.0.md` indexes the upstream keyframes, duration tokens, motion declarations, and reduced-motion rules under `packages/twenty-front/src` and `packages/twenty-ui/src`.

The harness drives the same shell surfaces now ported into Rust — the workspace header with Search and notification/avatar actions, the navigation rail toggled between Opened and Workspace sections, and a collapsible sidebar governed by a `is-rail` class on the workspace shell. Those structural changes are relevant because several animation probes locate components relative to `.light.gallery`, while the Rust shell injects the same interactive entry points.

## Project Structure
The animation parity test sits alongside other E2E and parity tools in `rust/tools/`, while the produced evidence lives in `rust/parity/ui/`.

```mermaid
graph TB
  Test["Animation Test Runner<br/>rust/tools/test-animation-browser.mjs"]
  Trunk["Trunk Build Server<br/>Port 4187"]
  Chrome["Headless Chrome + CDP<br/>Random debug port"]
  Gallery["Rust /gallery Page"]
  Layout["Workspace Shell<br/>layout.rs"]
  Checklist["Parity Checklist<br/>animation-browser-checklist-2.61.0.md"]
  Inventory["Upstream Inventory<br/>animation-inventory-2.61.0.md"]

  Test --> Trunk
  Test --> Chrome
  Chrome --> Gallery
  Gallery --> Layout
  Test --> Checklist
  Test --> Inventory
```

**Diagram sources**
- [test-animation-browser.mjs:3-20](file://rust/tools/test-animation-browser.mjs#L3-L20)
- [test-animation-browser.mjs:49-115](file://rust/tools/test-animation-browser.mjs#L49-L115)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)

**Section sources**
- [test-animation-browser.mjs:1-20](file://rust/tools/test-animation-browser.mjs#L1-L20)
- [animation-browser-checklist-2.61.0.md:1-20](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L20)
- [animation-inventory-2.61.0.md:1-12](file://rust/parity/ui/animation-inventory-2.61.0.md#L1-L12)

## Core Components
The harness consists of four tightly coupled responsibilities:

| Responsibility | Owning Implementation | Behavior |
|---|---|---|
| Process orchestration | Trunk spawn, process cleanup | Starts `trunk serve` on `127.0.0.1:4187` inside the front-end app root, waits for it to respond at `/gallery`, and exits if no compatible browser is found. |
| Browser selection | CHROME_BIN + fallback resolution | Selects an existing absolute Chrome path first; otherwise resolves a command-line name through `which`. Fails with an assertion when nothing is usable. |
| CDP control | WebSocket DevTools session | Resolves a free local port, connects to Chrome's JSON API, locates the `/gallery` tab, and sends CDP commands through a pending-command queue. |
| Interaction probe | DOM selectors, MutationObserver, computed-style snapshots | Clicks or hovers interactive items in `/gallery`, tracks `data-starting-style` and `data-ending-style` lifecycles, and records computed animation and transition properties each frame. |

**Section sources**
- [test-animation-browser.mjs:21-48](file://rust/tools/test-animation-browser.mjs#L21-L48)
- [test-animation-browser.mjs:49-115](file://rust/tools/test-animation-browser.mjs#L49-L115)
- [test-animation-browser.mjs:116-186](file://rust/tools/test-animation-browser.mjs#L116-L186)

## Architecture Overview
The runner follows a fixed initialization-to-evidence pipeline before exercising each UI interaction.

```mermaid
sequenceDiagram
    participant Node as "Node Test Runner"
    participant Trunk as "Trunk Server"
    participant OS as "OS Shell"
    participant Chrome as "Headless Chrome"
    participant CDP as "Chrome DevTools Protocol"
    participant Gallery as "Rust /gallery"
    participant Layout as "Workspace Shell"

    Node->>OS: Resolve CHROME_BIN or chrome binary
    OS-->>Node: Absolute path or command name
    Node->>Node: Allocate ephemeral port and temp profile
    Node->>Trunk: Spawn trunk serve on 127.0.0.1:4187
    Node->>Node: Poll GET http://127.0.0.1:4187/gallery
    Node->>Chrome: Launch with remote-debugging-port
    Chrome->>CDP: Expose /json/version and /json/list
    Node->>CDP: Find page whose URL contains /gallery
    Node->>CDP: Open WebSocket debugger channel
    Node->>Gallery: Navigate to http://127.0.0.1:4187/gallery
    Gallery->>Layout: Render header, navigation drawer, mobile nav
    Note over Gallery,Cdp: Run normal-motion assertions, then reduced-motion assertions
```

**Diagram sources**
- [test-animation-browser.mjs:21-48](file://rust/tools/test-animation-browser.mjs#L21-L48)
- [test-animation-browser.mjs:54-97](file://rust/tools/test-animation-browser.mjs#L54-L97)
- [test-animation-browser.mjs:115-141](file://rust/tools/test-animation-browser.mjs#L115-L141)
- [test-animation-browser.mjs:170-191](file://rust/tools/test-animation-browser.mjs#L170-L191)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)

## Detailed Component Analysis

### Runtime Bootstrap
The runner computes paths relative to its own module location and fixes the application root to `rust/crates/front-app`. It then selects `CHROME_BIN` when present and falls back to standard macOS Chrome, the `google-chrome` shell command, or `chromium`. An absolute pre-existing path takes priority over any installed binary lookup.

Before spawning the browser, it opens a temporary TCP server only to obtain a dynamic host-only port, then immediately closes that helper socket. The chosen CDP port stays open again when Chrome is launched with `--remote-debugging-port=...`.

```mermaid
flowchart TD
  Start(["Start test"]) --> ResolvePath["Resolve tool directory and appRoot"]
  ResolvePath --> SetPorts["Set Trunk port 4187 and appUrl"]
  SetPorts --> FindChrome{"CHROME_BIN exists?"}
  FindChrome -->|Yes| UseBin["Use CHROME_BIN"]
  FindChrome -->|No| TryWhich["Try google-chrome or chromium via which"]
  TryWhich --> HasBrowser{"Chrome resolved?"}
  UseBin --> Allocate["Allocate random CDP port"]
  TryWhich --> HasBrowser
  HasBrowser -->|No| Fail["Assert missing browser"]
  HasBrowser -->|Yes| Allocate
  Allocate --> SpawnTrunk["Spawn trunk serve"]
```

**Diagram sources**
- [test-animation-browser.mjs:3-17](file://rust/tools/test-animation-browser.mjs#L3-L17)
- [test-animation-browser.mjs:19-48](file://rust/tools/test-animation-browser.mjs#L19-L48)

**Section sources**
- [test-animation-browser.mjs:3-48](file://rust/tools/test-animation-browser.mjs#L3-L48)

### CDP Client Session
After confirming Trunk responds to a simple HTTP request, the script launches Chrome with flags suitable for automation: new-headless mode, sandbox disabled, GPU disabled, extensions disabled, background networking disabled, random user-data directory, and the previously selected debug port.

It then polls the Chrome DevTools JSON endpoints until the version endpoint responds, fetches the target list, picks the first page whose URL contains `/gallery`, and wraps messages with a numbered `pending` map. Each `send()` call creates a Promise that resolves or rejects according to whether the matching response contains an error.

Key client helpers include:
- `evaluate()` — executes arbitrary JavaScript in the page with promise handling.
- `waitSelector()` — repeatedly evaluates a selector query until expected presence changes.
- `mousePoint()`, `click()`, `hover()` — resolve element center coordinates and dispatch DOM or CDP mouse events.
- `frame()` — advances execution to the next animation frame by awaiting `requestAnimationFrame`.

**Section sources**
- [test-animation-browser.mjs:54-97](file://rust/tools/test-animation-browser.mjs#L54-L97)
- [test-animation-browser.mjs:101-139](file://rust/tools/test-animation-browser.mjs#L101-L139)

### Lifecycle Probing Strategy
Rather than relying solely on screenshots, the harness asserts the animation lifecycle through three complementary signals:

1. **Computed style snapshot:** For every inspected element, it reads `transition*`, `animation*`, `transform`, `transformOrigin`, `opacity`, `pointerEvents`, `zIndex`, `position`, `inert`, `hidden`, `state`, plus `inBody` and `insideGallery`.
2. **DOM attribute lifecycle:** A `MutationObserver` watches all elements matching `data-starting-style` and `data-ending-style`. It reports when either attribute appears or disappears during the interaction.
3. **Portal topology:** Portal-mounted components are asserted to be descendants of `document.body`, not `.gallery`, with `position: fixed` and stacking contexts at the expected z-index.

```mermaid
flowchart TD
  Entry(["Interact with component"]) --> Observe["Mount MutationObserver on document.body"]
  Observe --> AttributeSeen{"data-starting-style or data-ending-style seen?"}
  AttributeSeen -->|Starting| MarkStarting["probe.starting = true"]
  AttributeSeen -->|Ending| MarkEnding["probe.ending = true"]
  AttributeSeen -->|Neither| StyleSnapshot["Read computed styles"]
  StyleSnapshot --> NextFrame["Await requestAnimationFrame"]
  NextFrame --> MoreFrames{"Still animating?"}
  MoreFrames -->|Yes| StyleSnapshot
  MoreFrames -->|No| Publish["Attach lifecycle + style evidence"]
```

**Diagram sources**
- [test-animation-browser.mjs:143-186](file://rust/tools/test-animation-browser.mjs#L143-L186)

**Section sources**
- [test-animation-browser.mjs:143-186](file://rust/tools/test-animation-browser.mjs#L143-L186)

### Normal-Motion Assertions
Once the `.gallery-page` loads, the runner sets device metrics to `1280×900` with scale factor 1 and enables `prefers-reduced-motion: no-preference`. It then performs this sequence:

| Step | Interaction | Assertion Focus |
|---|---|---|
| Skeleton shimmer | Selects `.light.gallery .skeleton[data-animated]::after` | Keyframe name, 1.5s duration, `ease-in-out` timing, infinite iteration. |
| Menu | Clicks "Menu" trigger twice | Menu enters with opacity transition at 150 ms; closing sets ending state and makes pointer events inactive. |
| Select | Opens a select trigger containing "Pick a status" | Popup portal is `fixed`, attached to body, outside gallery, z-index 2147483647, 150 ms transition, ending state on close. |
| Tooltip | Focuses the tooltip trigger and blurs to exit | Fixed-position popup with two 150 ms transitions on open, ending state on exit. |
| Popover | Clicks "Actions" popover trigger | Fixed, body-rooted, outside gallery, 150 ms opacity transition. |
| Collapsible | Expands Details, then closes | Height and opacity transitions at 300 ms `ease-in-out`; element becomes hidden afterward. |
| Toast | Dismisses with keyboard focus moved to viewport | Exit durations, pointer events off, inert applied, `aria-hidden="true"`, viewport focused before inert. |
| Dialog (backdrop) | Opens, clicks inside, then clicks outside | Backdrop precedes viewport sibling; outside hit reaches viewport; entering fade settles before click; ending state during close. |
| Dialog (backdrop-less) | Opens "Open backdrop-less modal" | No backdrop node, viewport has `data-backdrop-hidden="true"`, viewport pointer-events none, popup pointer-events auto. Outside click does not dismiss; Escape does. |

All assertions attach collected evidence to the final output record rather than silently passing.

```mermaid
sequenceDiagram
    participant Runner as "Test Runner"
    participant CDP as "DevTools Protocol"
    participant Page as "Gallery Page"
    participant DOM as "Component DOM"

    Runner->>CDP: Emulation.setDeviceMetricsOverride
    Runner->>CDP: Emulation.setEmulatedMedia(no-preference)
    Runner->>Page: Navigate to /gallery
    Runner->>Page: Wait for .gallery-page
    Runner->>Page: Select skeleton and assert animationName/duration/timing
    Runner->>Page: Open/close menu
    Page-->>Runner: Verify transitionProperty, transitionDuration
    Runner->>Page: Open/select/close select
    Page-->>Runner: Verify portal position, zIndex, ending style
    Runner->>Page: Open/close dialog
    Page-->>Runner: Verify lifecycle attributes and pointer events
    Runner->>Page: Close backdrop-less dialog with Escape
    Page-->>Runner: Assert ending-state exit without backdrop
```

**Diagram sources**
- [test-animation-browser.mjs:170-191](file://rust/tools/test-animation-browser.mjs#L170-L191)
- [test-animation-browser.mjs:193-340](file://rust/tools/test-animation-browser.mjs#L193-L340)
- [test-animation-browser.mjs:342-425](file://rust/tools/test-animation-browser.mjs#L342-L425)

**Section sources**
- [test-animation-browser.mjs:170-191](file://rust/tools/test-animation-browser.mjs#L170-L191)
- [test-animation-browser.mjs:193-425](file://rust/tools/test-animation-browser.mjs#L193-L425)

### Reduced-Motion Pass
After completing the normal-motion suite, the runner switches the emulation media feature to `prefers-reduced-motion: reduce`, reloads `/gallery`, focuses the tooltip trigger again, and validates:

- `matchMedia('(prefers-reduced-motion: reduce)').matches` is truthy.
- Button and switch-thumb transition properties resolve to `none`.
- Collapsible content retains its transition properties but with zero seconds duration.
- Toast item transition is `none`.
- Toast countdown is hidden with `display: none`.
- Tooltip transition is `none`.

These expectations correspond to component-specific Twenty 2.61.0 reduced-motion rules described in the checklist. Components such as dialogs, menus, selects, popovers, the command panel, and regular side-panel width are not expected to suppress their primary motion unless their upstream 2.61.0 definitions explicitly override the preference.

```mermaid
flowchart TD
  StartRM["Switch emulation to prefers-reduced-motion: reduce"] --> Reload["Reload /gallery and wait for .gallery-page"]
  Reload --> Activate["Focus tooltip trigger"]
  Activate --> SampleProps["Sample button, switch thumb, collapsible, toast, tooltip, skeleton"]
  SampleProps --> Validate["Assert property-specific reduced-motion contract"]
  Validate --> Evidence["Attach reducedMotion evidence"]
```

**Diagram sources**
- [test-animation-browser.mjs:427-454](file://rust/tools/test-animation-browser.mjs#L427-L454)
- [animation-browser-checklist-2.61.0.md:90-120](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L90-L120)

**Section sources**
- [test-animation-browser.mjs:427-454](file://rust/tools/test-animation-browser.mjs#L427-L454)
- [animation-browser-checklist-2.61.0.md:80-120](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L80-L120)

## Dependency Analysis
The animation test depends on external processes more than most unit tests. Its direct dependencies break down into Node modules, build infrastructure, and a browser runtime.

```mermaid
graph LR
  NodeFS["fs/promises, fs, os"]
  Net["node:net"]
  Child["node:child_process"]
  Events["node:events"]
  Path["node:path, node:url"]
  CDP["Chrome DevTools Protocol"]
  TrunkCLI["Trunk CLI"]
  FrontApp["rust/crates/front-app"]

  Test["test-animation-browser.mjs"] --> NodeFS
  Test --> Net
  Test --> Child
  Test --> Events
  Test --> Path
  Test --> CDP
  Test --> TrunkCLI
  TrunkCLI --> FrontApp
```

**Diagram sources**
- [test-animation-browser.mjs:1-12](file://rust/tools/test-animation-browser.mjs#L1-L12)
- [test-animation-browser.mjs:23-24](file://rust/tools/test-animation-browser.mjs#L23-L24)

Potential coupling concerns:

- **Process lifetime:** Trunk and Chrome are spawned directly by the runner. If the process table lacks one, the harness must detect and handle it.
- **Binary availability:** Missing `CHROME_BIN` or unresolved `google-chrome`/`chromium` fails fast; it does not degrade gracefully to another test mode.
- **Timing sensitivity:** Several assertions rely on delays (`80ms`, `75ms`, `150ms`, `325ms`) between interaction and sampling. Flaky systems may need tolerance rather than hard delays.
- **Styling assumptions:** Tests assume light-mode `.light.gallery` context and specific Twenty CSS class names. Any upstream rebrand or selector change will invalidate the relevant assertions.
- **Shell rendering dependency:** The runner navigates through `/gallery` built from `rust/crates/front-app`, which now renders the Rust workspace shell. Structural shifts in the header, navigation drawer, or collapsed rail can surface unexpected extra nodes or selectors even when animation contracts remain valid.

**Section sources**
- [test-animation-browser.mjs:1-48](file://rust/tools/test-animation-browser.mjs#L1-L48)
- [test-animation-browser.mjs:54-139](file://rust/tools/test-animation-browser.mjs#L54-L139)
- [test-animation-browser.mjs:193-425](file://rust/tools/test-animation-browser.mjs#L193-L425)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)

## Layout and Navigation Surface
Although the animation harness is primarily concerned with motion contracts, the current Rust layout implementation materially alters the DOM the harness interacts with. `WorkspaceLayout` in `rust/crates/front-app/src/layout.rs` renders:

| Shell Region | Current Behavior | Relevance to Animation Probes |
|---|---|---|
| Header | Logo link to `/objects/people`, a global Search button triggering the command menu, and action buttons for notifications, theme toggle, and user avatar/sign-out. | Provides header-level search and menu entry points consistent with Twenty's shell; anchors used by top-of-gallery selectors such as `.light.gallery .t-button`. |
| Navigation drawer header | Workspace switcher with "Nudge workspace" label and collapse/expand controls whose aria-label and title flip depending on `drawer_collapsed`. | Adds real drawer-toggle interaction rather than a static reference artifact; the harness already exercises drawer width transitions against `.light.gallery .t-navigationDrawer`. |
| Navigation tab switcher | Home and Settings tabs matched by route prefix, with Home routing to `/objects/people` and Settings to `/settings`. | Replaces older `getting-started`/`automations` static items referenced by earlier parity worktrees; selectors still resolve through shared Twenty classes, but visible routes are now object-driven. |
| Opened section | Only non-system, non-remote active objects grouped under a heading labelled `"Opened"`. Objects sort by `label_plural`. | Reduces fallback rows compared with earlier implementations that rendered every metadata object; fewer rows means fewer stale nodes behind animation probes. |
| Workspace section | Non-system active objects under a heading labelled `"Workspace"` with an Edit navigation button (placeholder). | Matches the requested restructured Opened then Workspace grouping; the Edit button is currently a placeholder without persisted editing capability. |
| Collapsed rail state | `is-rail` added to the workspace shell container when `drawer_collapsed` matches `(max-width: 768px)` or is manually toggled; `drawer-tab-switcher` and `drawer-nav` remain in the document and animate through the shared drawer widths. | Gives the harness a reliable layout hook to inspect collapsed geometry, though the dedicated pixel comparison run was not captured. |
| Mobile navigation bar | Bottom pill with Home link to `/getting-started` and a mobile Search button invoking the command menu. | Confirms legacy routing remains available for mobile; desktop parity checks continue through `.navigation-drawer`. |

The corresponding stylesheet in `rust/crates/front-app/assets/drawer-tabs.css` defines the drawer header border (`border-bottom: 1px solid var(--t-border-color-medium)`), drawer-item transitions, label expansion, and workspace-section labeling needed for pixel-correct drawer layouts. These CSS rules complement the Rust-generated structure rather than replacing the component logic.

```mermaid
flowchart TD
  Auth["Authenticated workspace session"] --> LoadMetadata["Load ObjectMetadata"]
  LoadMetadata --> FilterObjects["Filter active, non-system, non-remote"]
  FilterObjects --> SortByPlural["Sort by label_plural"]
  SortByPlural --> SplitSections["Split into Opened vs Workspace"]
  SplitSections --> RenderHeader["Render header with Search, Notifications, Avatar"]
  SplitSections --> RenderDrawer["Render navigation drawer"]
  RenderDrawer --> ToggleCollapse{"Toggle collapse?"}
  ToggleCollapse -->|Collapsed| AddRail["Add is-rail on workspace-shell"]
  ToggleCollapse -->|Expanded| RemoveRail["Remove is-rail on workspace-shell"]
```

**Diagram sources**
- [layout.rs:57-101](file://rust/crates/front-app/src/layout.rs#L57-L101)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)

**Residual gaps noted by the parity assessment:**

- **Header-band geometry:** A mismatch between the literal workspace-name string and the upstream reference contributes measured bottom/right pixel differences around `selectors.badge.children[0].rect`.
- **Extra rows from a real-object fallback:** When the active route resolves to a real object, the drawer may render duplicate sections or fallback entries, requiring careful visual inspection even if animation selectors pass.
- **Uncaptured collapsed-state pixels:** There is no dedicated screenshot/diff for the `is-rail` collapsed state; animations are exercised but full pixel parity for the narrow rail has not been recorded.
- **Non-functional Edit navigation:** The "Edit navigation" action is a placeholder icon without backend or wire support; it should not be treated as a completed workflow.
- **No persisted recent-object history:** Only `opened_objects` keyed by the active route is rendered; there is no long-lived recently viewed object list beyond the current navigation path.
- **Settings leaf placeholder status:** While navigation groups were updated to use the reference User / Workspace / Other model, many settings leaves remain un-ported placeholders and cannot be interpreted as parity-complete editors.

These residual areas belong to the broader Live welcome-plane measurement and remaining UI units tracked in `rust/UI_PARITY.md`; they do not invalidate the animation contracts themselves, but they explain where the layout content diverges from Twenty 2.61.0 independently of motion behavior.

**Section sources**
- [layout.rs:57-101](file://rust/crates/front-app/src/layout.rs#L57-L101)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)
- [drawer-tabs.css:1-60](file://rust/crates/front-app/assets/drawer-tabs.css#L1-L60)
- [drawer-tabs.css:180-340](file://rust/crates/front-app/assets/drawer-tabs.css#L180-L340)
- [UI_PARITY.md:66-96](file://rust/UI_PARITY.md#L66-L96)

## Performance Considerations
The harness is an integration check, not a benchmark. Its performance characteristics reflect deliberate safeguards over speed:

| Aspect | Cost | Rationale |
|---|---|---|
| Building gallery assets | One-time build per run | Ensures production-like Trunk output rather than dev-only bundles. |
| Browser startup | High, once per run | Headless Chrome requires process launch, profile creation, and CDP connection. |
| Waiting loops | Bounded timeouts | Uses up to 180 seconds for long waits and 10 seconds for selector waits to tolerate slow CI systems. |
| Frame stepping | Linear in interactions | Explicit delays and `requestAnimationFrame` sampling ensure animations settle before assertions. |
| CDP payload traffic | Moderate | Each mutation observation and computed-style sample travels over a WebSocket message. |
| Layout reflow | Secondary concern | Changing drawer width, collapsing the rail, opening portals, and switching themes each cause layout/paint activity proportional to the current shell surface. |

Optimization opportunities should prioritize determinism:
- Convert fixed delays around known animation durations into conditional polling using the observed `data-ending-style` removal.
- Batch computed style queries across multiple selectors in a single `evaluate()` call.
- Reuse an existing CDP target where possible instead of launching a fresh browser for each regression suite.
- Keep navigation fixtures minimal when the goal is to exercise an animation contract rather than validate the whole object catalogue.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Chrome Is Not Found
**Symptom:** The script fails early with an assertion about setting `CHROME_BIN` or installing Chrome/Chromium.  
**Cause:** Neither `CHROME_BIN` nor any fallback candidate resolves to an existing binary or shell command.  
**Resolution:** Export `CHROME_BIN` pointing to an absolute Chrome or Chromium executable path supported by the `--headless=new` flag.

**Section sources**
- [test-animation-browser.mjs:19-48](file://rust/tools/test-animation-browser.mjs#L19-L48)

### Trunk Does Not Serve /gallery
**Symptom:** A timeout waiting for "Trunk gallery".  
**Cause:** The Trunk server failed to start, bound elsewhere, or the `/gallery` route is unavailable.  
**Resolution:** Confirm that `rust/crates/front-app` builds successfully through Trunk and that the app exposes `/gallery`.

**Section sources**
- [test-animation-browser.mjs:49-64](file://rust/tools/test-animation-browser.mjs#L49-L64)

### Chrome DevTools Protocol Is Unavailable
**Symptom:** A timeout waiting for "Chrome DevTools protocol".  
**Cause:** Chrome did not bind the requested debug port, or the browser launched a different profile/tab before CDP was ready.  
**Resolution:** Clear stale Chrome profiles, verify the allocated port, and inspect whether another process owns it.

**Section sources**
- [test-animation-browser.mjs:65-115](file://rust/tools/test-animation-browser.mjs#L65-L115)

### Selector Cannot Be Found
**Symptom:** An assertion reports that a selector such as a tooltip, select popup, or dialog was not found within the configured timeout.  
**Cause:** Gallery content changed, theme prefix differs from `.light.gallery`, or a component mounts later than expected.  
**Resolution:** Add targeted logging around the failing step and align the CSS selector with the current Twenty 2.61.0 interface rather than widening the test globally.

**Section sources**
- [test-animation-browser.mjs:128-139](file://rust/tools/test-animation-browser.mjs#L128-L139)

### Portal Is Not Rooted at Document Body
**Symptom:** Assertions for `inBody` fail or `insideGallery` remains true for a portal component.  
**Cause:** The component renders inside the gallery container instead of being teleported to the top-level DOM.  
**Resolution:** Move the portal mounting logic so the overlay is attached to `document.body`; this matches the Twenty 2.61.0 expectation used throughout the checklist.

**Section sources**
- [test-animation-browser.mjs:155-169](file://rust/tools/test-animation-browser.mjs#L155-L169)
- [animation-browser-checklist-2.61.0.md:50-89](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L50-L89)

### Reduced-Motion Values Do Not Match Expectations
**Symptom:** Reduced-motion evidence shows unexpected non-zero durations or active transitions.  
**Cause:** Media query evaluation, stylesheet precedence, or upstream/component changes altered reduced-motion behavior.  
**Resolution:** Refresh after switching emulation, inspect the actual `prefers-reduced-motion` result in evidence, and update expectations only after confirming the intended behavior against Twenty 2.61.0.

**Section sources**
- [animation-browser-checklist-2.61.0.md:90-120](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L90-L120)
- [test-animation-browser.mjs:427-454](file://rust/tools/test-animation-browser.mjs#L427-L454)

### Drawer Structure Differs From Expectation
**Symptom:** Tests navigating through `/gallery` observe unfamiliar "Opened" and "Workspace" sections, duplicated rows, or a header containing a Search button and a workspace switcher labelled "Nudge workspace".  
**Cause:** The Rust shell replaced earlier `getting-started`/`Automations`/static items with a live, metadata-driven drawer and added two header actions. Geometry mismatches around workspace name also contribute to the landing-page residuals reported in the parity audit.  
**Resolution:** Treat this as a layout/content gap, not automatically as an animation failure. Confirm that the failing step targets the intended Twenty component (menu, popover, tooltip, dialog, etc.), isolate whether the wrong row is selected, and compare the measured workspace-name literal and badge geometry against `rust/UI_PARITY.md`.

**Section sources**
- [layout.rs:57-101](file://rust/crates/front-app/src/layout.rs#L57-L101)
- [layout.rs:240-434](file://rust/crates/front-app/src/layout.rs#L240-L434)
- [UI_PARITY.md:98-120](file://rust/UI_PARITY.md#L98-L120)

## Conclusion
The animation parity harness converts Twenty 2.61.0 animation contracts into an executable, CDP-driven check against Nudge's Rust UI. It emphasizes observable behavior—portal placement, z-index stacking, enter/exit lifecycle attributes, computed animation properties, and reduced-motion overrides—rather than visual diff screenshots alone.

The current workspace shell is now responsible for the header and navigation drawer exercised by these tests. That makes it important to distinguish layout/content residuals — such as the hardcoded "Nudge workspace" label, the new header actions, the Opened/Workspace section structure, the placeholder Edit navigation, and the missing persisted recent-object history — from animation-contract failures. Visual parity issues documented in `rust/UI_PARITY.md` explain the former; the harness remains the authoritative check on the latter.

For future maintenance:
- Keep `/gallery` interactions stable enough for consistent navigation.
- Tie selectors and expectations to Twenty 2.61.0 reference commits whenever behavior changes.
- Prefer condition-based settling of animations over fixed delays.
- Record collapsed-rail screenshots separately when pixel parity is the goal.
- Treat checklist inventory evidence as authoritative documentation for upstream parity; treat the harness output as proof that the current Rust implementation agrees.