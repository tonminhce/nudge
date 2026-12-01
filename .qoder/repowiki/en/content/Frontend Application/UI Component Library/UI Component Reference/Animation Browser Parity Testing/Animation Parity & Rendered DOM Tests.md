# Animation Parity & Rendered DOM Tests

<cite>
**Referenced Files in This Document**
- [test-animation-browser.mjs](file://rust/tools/test-animation-browser.mjs)
- [animation-browser-evidence.json](file://rust/parity/ui/animation-browser-evidence.json)
- [animation-browser-checklist-2.61.0.md](file://rust/parity/ui/animation-browser-checklist-2.61.0.md)
- [rendered_dom.rs](file://rust/crates/front-app/src/rendered_dom.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Animation Browser Harness](#animation-browser-harness)
4. [Evidence Artifacts](#evidence-artifacts)
5. [Rendered DOM Parser](#rendered-dom-parser)
6. [Animation Gate Coverage](#animation-gate-coverage)
7. [Architecture Overview](#architecture-overview)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
The animation parity lane ensures that Nudge’s Rust front end produces visual and behavioral animation outcomes equivalent to Twenty CRM 2.61.0. The lane no longer relies solely on the general UI parity gate. It has a dedicated browser-based harness, collected evidence artifacts, and a shared HTML parser extracted from merge tests. Its primary responsibility is asserting toast and overlay animations through their complete lifecycle transitions: mount with starting styles, run opening transitions/animations, reach settled state, begin exit with ending styles, honor inert pointer protection during fade-out, and finally unmount when the transition ends.

## Project Structure
The relevant pieces live under three layers of the repository:

| Area | Responsibility |
|---|---|
| `rust/tools/test-animation-browser.mjs` | Headless harness that boots Trunk, launches Chrome via Chrome DevTools Protocol, drives gallery interactions, observes rendered DOM markers, and writes structured evidence. |
| `rust/parity/ui/animation-browser-checklist-2.61.0.md` | Human-readable checklist linking observed behavior to upstream component sources and defining computed-style capture expectations. |
| `rust/parity/ui/animation-browser-evidence.json` | Persisted output from a passing harness run; contains browser metadata, viewport settings, normal-motion values, and reduced-motion assertions. |
| `rust/crates/front-app/src/rendered_dom.rs` | Shared Leptos/Tachys rendered HTML parser used by parity checks independent of the CSS animation layer. |

```mermaid
graph TB
    Sub["Rust Animation Parity Layer"]
    Harness["test-animation-browser.mjs"]
    Checklist["animation-browser-checklist-2.61.0.md"]
    Evidence["animation-browser-evidence.json"]
    Parser["front-app/src/rendered_dom.rs"]
    Gallery["Nudge /gallery runtime"]
    Chrome["Headless Chrome (CDP)"]

    Harness --> Gallery
    Harness --> Chrome
    Harness --> Evidence
    Checklist --> Evidence
    Parser --> Evidence
```

**Diagram sources**
- [test-animation-browser.mjs:1-20](file://rust/tools/test-animation-browser.mjs#L1-L20)
- [test-animation-browser.mjs:197-202](file://rust/tools/test-animation-browser.mjs#L197-L202)
- [test-animation-browser.mjs:464-493](file://rust/tools/test-animation-browser.mjs#L464-L493)
- [animation-browser-checklist-2.61.0.md:1-20](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L20)
- [animation-browser-evidence.json:1-10](file://rust/parity/ui/animation-browser-evidence.json#L1-L10)
- [rendered_dom.rs:1-30](file://rust/crates/front-app/src/rendered_dom.rs#L1-L30)

**Section sources**
- [test-animation-browser.mjs:1-50](file://rust/tools/test-animation-browser.mjs#L1-L50)
- [animation-browser-checklist-2.61.0.md:1-20](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L20)

## Animation Browser Harness
The harness is an end-to-end driver rather than a unit test. It performs these phases:

1. **Environment discovery.** It resolves a local or installed Chrome binary through `CHROME_BIN`, known macOS paths, or a shell lookup. If none is available, the assertion fails early.
2. **DevTools port allocation.** A temporary `net.Server` reserves one free loopback port for the Chrome DevTools protocol, then closes itself immediately so CDP can bind it later.
3. **Trunk bootstrap.** It spawns `trunk serve --address 127.0.0.1 --port 4187` under `crates/front-app` and waits until `http://127.0.0.1:4187/gallery` returns success.
4. **Chrome session setup.** It starts headless Chrome with sandbox, GPU, networking, extension, background process, and devtools flags disabled, pointing at the gallery URL and storing a fresh user-data directory under the system temp directory.
5. **CDP handshake.** It polls `/json/version` until the DevTools protocol responds, fetches targets, and selects the page whose URL includes `/gallery`.
6. **Interaction primitives.** It exposes selectors, click helpers with optional text matching, `requestAnimationFrame` waiting, computed-style reading, and lifecycle monitoring.
7. **Browser emulation.** It sets a desktop viewport of 1280×900, disables mobile emulation, and forces `prefers-reduced-motion: no-preference`.
8. **Normal motion run.** It navigates to the gallery, asserts `.gallery-page` exists, samples skeleton shimmer animations, executes toast/menu/select/tooltip/popover/collapsible/side-panel/drawer/dialog/toast dismiss/exit flows, and collects computed style properties and DOM marker states.
9. **Reduced motion run.** It re-emulates `prefers-reduced-motion: reduce`, reloads, and asserts representative reduced-motion behaviors across buttons, switch thumbs, collapsibles, toast countdown, tooltips, skeleton shimmer, and the mobile toast viewport offset.
10. **Artifact emission.** It serializes all evidence and writes `animation-browser-evidence.json`.

```mermaid
sequenceDiagram
    participant Node as "Node.js harness"
    participant Trunk as "Trunk server"
    participant Chrome as "Headless Chrome"
    participant CDP as "DevTools Protocol"
    participant App as "Nudge /gallery"
    
    Node->>Trunk: spawn("trunk serve", ":4187")
    Node->>Trunk: wait until "/gallery" responds
    Node->>Chrome: launch headless with CDP port
    Chrome->>CDP: open DevTools connection
    Node->>CDP: navigate("/gallery")
    CDP-->>Node: gallery target found
    Node->>CDP: emulate 1280x900, no preference
    CDP-->>App: render gallery page
    App->>CDP: mutation observer marks
    Node->>Node: interact menu/select/popover/toast/dialog
    Node->>Node: observe data-starting/data-ending lifecycle
    Node->>Node: write animation-browser-evidence.json
```

**Diagram sources**
- [test-animation-browser.mjs:22-104](file://rust/tools/test-animation-browser.mjs#L22-L104)
- [test-animation-browser.mjs:105-196](file://rust/tools/test-animation-browser.mjs#L105-L196)
- [test-animation-browser.mjs:197-337](file://rust/tools/test-animation-browser.mjs#L197-L337)
- [test-animation-browser.mjs:380-493](file://rust/tools/test-animation-browser.mjs#L380-L493)

The harness does not merely assert a final screenshot. It reads per-element computed style properties, verifies portal attachment points such as position, z-index, inertness, and body containment, and confirms that lifecycle markers appear only while animations are active. For example, it asserts skeleton shimmer properties after page load and captures toast paused/resumed durations through monotonic timing.

**Section sources**
- [test-animation-browser.mjs:1-50](file://rust/tools/test-animation-browser.mjs#L1-L50)
- [test-animation-browser.mjs:86-196](file://rust/tools/test-animation-browser.mjs#L86-L196)
- [test-animation-browser.mjs:197-337](file://rust/tools/test-animation-browser.mjs#L197-L337)
- [test-animation-browser.mjs:464-493](file://rust/tools/test-animation-browser.mjs#L464-L493)

## Evidence Artifacts
`animation-browser-evidence.json` is deterministic in structure but environment-sensitive in concrete values. Its documented top-level fields include:

| Field | Meaning |
|---|---|
| `browser` | Chrome version string reported by `/json/version`. |
| `viewport` | Emulated viewport array, currently `[1280, 900]`. |
| `normalMotion` | Per-component captured computed styles, lifecycle state, and timing results recorded during normal motion runs. |

Under `normalMotion`, the current artifact covers:

| Key | Observed Behavior |
|---|---|
| `skeletonShimmer` | Shimmer keyframe name, duration, easing, infinite iteration count, and transform. |
| `toastCountdown` | Toast item state (`visible`, `exiting`, `paused`), playback state, duration, measured pause time, and resumed duration before dismissal. |
| `menuOpen` / `menuExit75ms` | Popover-style menu with opacity transition, enter ease-out vs exit ease-in, pointer-event control, inert closing state, and removal after the full exit duration. |
| `selectPortalOpen` / `selectExit75ms` | Portaled select list attached outside `.gallery`, fixed positioning, high z-index, closed + inert behavior, and post-exit node removal. |
| `tooltipPortalOpen` | Portaled tooltip with multi-property transition and explicit transform easing. |
| `popoverPortalOpen` | Portaled popover with basic opacity transition and non-gallery attachment. |
| `collapsibleExit` | Multi-property height and opacity collapse transitioning into hidden state. |

The checklist explicitly distinguishes screenshot comparison from proper animation parity work. It recommends recording computed-style tuples and frame elapsed times under both `prefers-reduced-motion: no-preference` and `prefers-reduced-motion: reduce`.

**Section sources**
- [animation-browser-evidence.json:1-110](file://rust/parity/ui/animation-browser-evidence.json#L1-L110)
- [animation-browser-checklist-2.61.0.md:1-40](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L40)

## Rendered DOM Parser
The file `rust/crates/front-app/src/rendered_dom.rs` implements a compact tree walker over serialized Leptos/Tachrows HTML. Its public surface centers on two types:

| Type or Function | Role |
|---|---|
| `RenderedNode` | Represents a parsed element carrying tag name, `role`, parent role, and an attribute map. It exposes a helper method for checking whether a class name is present. |
| `rendered_nodes(html)` | Parses normalized HTML into a depth-first node list. It records every start and empty element, assigns each node its immediate parent's role, and discards plain text events. |

The parser also handles a Tachyons-like serialized form by normalizing self-closing void elements. When an unclosed void element such as `br`, `hr`, `img`, `input`, `link`, or `meta` appears without a trailing slash, it inserts one so `quick_xml::Reader` can consume it. Unknown attributes or parsing errors propagate directly as parse panics rather than silently dropping nodes.

```mermaid
classDiagram
    class RenderedNode {
        +string tag
        +string? role
        +string? parent_role
        +map~string,string~ attributes
        +attribute(name) string?
        +has_class(name) bool
    }

    class RenderedDOM {
        +rendered_nodes(html) RenderedNode[]
    }

    RenderedNode --> RenderedDOM : "produced by"
```

**Diagram sources**
- [rendered_dom.rs:1-30](file://rust/crates/front-app/src/rendered_dom.rs#L1-L30)
- [rendered_dom.rs:32-86](file://rust/crates/front-app/src/rendered_dom.rs#L32-L86)

### Complexity and Data Structures
- Time complexity of `rendered_nodes` is linear in the length of the input HTML string because it scans once and emits one `RenderedNode` per element token.
- Space complexity is linear in the number of DOM nodes plus the internal stack of parent roles. Each node retains its full attribute map, so large rendered pages allocate proportionally more memory.
- The void-element normalization walks the character buffer exactly once and appends to a pre-sized string buffer, avoiding repeated reallocations.

### Error Handling
Parse errors call `panic!`, treating invalid rendered HTML as a programmer contract violation rather than a recoverable runtime result. This matches parity-test semantics: if the renderer emits malformed HTML, the test should fail loudly so the source change is investigated directly.

```mermaid
flowchart TD
    Start["Receive serialized HTML"] --> Normalize["Normalize self-closing void elements"]
    Normalize --> Reader["Initialize XML reader with trimmed text"]
    Reader --> Loop{"Next event"}
    Loop -->|Start| PushNode["Collect attributes<br/>Push role stack<br/>Append node"]
    Loop -->|Empty| LeafNode["Collect attributes<br/>Append node"]
    Loop -->|End| PopRole["Pop parent role"]
    Loop -->|Eof| Done["Return nodes"]
    Loop -->|Error| Panic["Panicking parse error"]
```

**Diagram sources**
- [rendered_dom.rs:87-131](file://rust/crates/front-app/src/rendered_dom.rs#L87-L131)

**Section sources**
- [rendered_dom.rs:1-131](file://rust/crates/front-app/src/rendered_dom.rs#L1-L131)

## Animation Gate Coverage
The checklist and harness together enforce several important conditions for toast and overlay animations:

| Requirement | How It Is Verified |
|---|---|
| Animations must complete their full lifecycle, not just mount. | Lifecycle probes watch `data-starting-style` and `data-ending-style`; entrance and exit flows are asserted separately. |
| Portal elements must be mounted outside `.gallery`. | Computed style queries include `inBody`, `insideGallery`, position, z-index, and closest-gallery checks. |
| Toast countdown must pause under hover/focus and resume afterward. | The harness measures paused and resumed durations and records the resulting item style and focus state. |
| Exit animations must disable pointer interaction and make nodes inert before removal. | Closing menus, selects, tooltips, popovers, collapsibles, toasts, and dialogs assert `pointer-events`, `inert`, and eventual DOM removal. |
| Skeleton shimmer properties must match expected keyframe naming and animation metrics. | A direct skeleton shimmer assertion occurs at normal-motion initialization. |
| Reduced motion must cancel or neutralize motion where required. | A separate reduced-motion run asserts button, switch, toast, tooltip, collapsible, skeleton, and mobile toast viewport rules. |

This design corrects a naive approach that would compare screenshots or validate a single intermediate tick. By anchoring the assertion on DOM markers injected by rendering logic, the suite guards against regressions where animated elements remain visible, stay interactive during exit, never remove themselves, or move between stacking contexts unexpectedly.

```mermaid
stateDiagram-v2
    [*] --> Unmounted
    Unmounted --> Starting : "Mount with data-starting-style"
    Starting --> Entering : "First animation frame"
    Entering --> Settled : "Entering transition completes"
    Settled --> Ending : "Exit triggered with data-ending-style"
    Ending --> Removed : "Exit transition finishes"
    Removing --> Removed : "Transition cancelled and cleaned up"
```

The diagram describes the lifecycle the harness validates; the actual DOM state uses `data-starting-style`, `data-ending-style`, computed opacity, inertness, pointer events, and eventual node removal.

**Diagram sources**
- [test-animation-browser.mjs:149-180](file://rust/tools/test-animation-browser.mjs#L149-L180)
- [animation-browser-checklist-2.61.0.md:41-124](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L41-L124)

**Section sources**
- [test-animation-browser.mjs:149-196](file://rust/tools/test-animation-browser.mjs#L149-L196)
- [animation-browser-checklist-2.61.0.md:41-124](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L41-L124)

## Architecture Overview
The animation parity layer spans JavaScript harness code, browser-rendered DOM, and Rust-side rendered output checks.

```mermaid
graph LR
    JS["Node.js harness<br/>test-animation-browser.mjs"]
    CHROMEDev["Chrome CDP"]
    App["Leptos/Tachyons rendered DOM"]
    Style["CSS transitions/animations"]
    JSON["animation-browser-evidence.json"]
    RS["rendered_dom.rs parser"]

    JS --> CHROMEDev
    CHROMEDev --> App
    App --> Style
    Style --> JSON
    RS --> JSON
```

The chart shows that the harness controls Chrome, Chrome renders the application, the application’s styling produces the observed animations, and the harness persists those observations. The Rust-side parser represents a parallel concern: it parses structural markup, whereas the harness focuses on timing, layout, and computed animation behavior.

**Diagram sources**
- [test-animation-browser.mjs:86-202](file://rust/tools/test-animation-browser.mjs#L86-L202)
- [animation-browser-evidence.json:1-10](file://rust/parity/ui/animation-browser-evidence.json#L1-L10)
- [rendered_dom.rs:32-86](file://rust/crates/front-app/src/rendered_dom.rs#L32-L86)

**Section sources**
- [test-animation-browser.mjs:86-202](file://rust/tools/test-animation-browser.mjs#L86-L202)
- [animation-browser-evidence.json:1-110](file://rust/parity/ui/animation-browser-evidence.json#L1-L110)

## Dependency Analysis
The animation parity components depend on one another as follows:

| Dependency | Direction | Reason |
|---|---|---|
| `test-animation-browser.mjs` depends on system Chrome availability | External | Needs a browser capable of the new headless mode and Chrome DevTools Protocol. |
| `test-animation-browser.mjs` depends on Trunk | Toolchain | Boots the built frontend under `crates/front-app`. |
| `test-animation-browser.mjs` depends on the Nudge `/gallery` route | Runtime | All interactions occur inside the gallery. |
| `test-animation-browser.mjs` writes `animation-browser-evidence.json` | Output | Provides machine-readable evidence consumed by CI or reviewers. |
| `animation-browser-checklist-2.61.0.md` references upstream Twenty paths | Cross-project | Keeps parity claims traceable to `Twenty CRM 2.61.0`. |
| `rendered_dom.rs` is independent of the harness | Coexistence | It serves parity tests that examine rendered DOM structure; the animation harness examines rendered browser state instead. |

There is no circular dependency among these files. The harness produces evidence; the checklist documents how to interpret it; the Rust parser serves broader rendered DOM parity needs and is conceptually related but not imported by the harness.

```mermaid
graph LR
    Harness["test-animation-browser.mjs"] --> Evidence["animation-browser-evidence.json"]
    Harness -->|Boots| Trunk["Trunk /front-app"]
    Harness -->|Interacts| Gallery["Nudge /gallery"]
    Checklist["animation-browser-checklist-2.61.0.md"] --> Evidence
    Parser["rendered_dom.rs"] -. Conceptual relation .-> Evidence
```

**Diagram sources**
- [test-animation-browser.mjs:1-35](file://rust/tools/test-animation-browser.mjs#L1-L35)
- [test-animation-browser.mjs:197-202](file://rust/tools/test-animation-browser.mjs#L197-L202)
- [animation-browser-checklist-2.61.0.md:1-20](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L20)
- [rendered_dom.rs:1-30](file://rust/crates/front-app/src/rendered_dom.rs#L1-L30)

**Section sources**
- [test-animation-browser.mjs:1-50](file://rust/tools/test-animation-browser.mjs#L1-L50)
- [animation-browser-checklist-2.61.0.md:1-20](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L1-L20)

## Performance Considerations
The harness deliberately favors correctness over speed:

- Waiting functions use up to 180 seconds for broad waits like gallery readiness or CDP startup, with polling intervals around 100 ms.
- Selector presence/wait operations default to 10-second waits.
- Each DOM style capture and lifecycle probe runs inside evaluated expressions.
- The entire normal-motion and reduced-motion sequences execute sequentially.

This makes the test robust against slow development builds, CPU-constrained CI workers, and first-frame scheduling variance. However, developers should keep in mind that a failed animation regression can hold up the pipeline until the underlying render path stabilizes or timeouts are tuned intentionally.

The Rust-side parsed DOM is efficient, but parity tests still pay a linear cost per serialized node. Large record lists or deeply nested modals will generate larger `RenderedNode` arrays, increasing parsing time and heap usage.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
Common issues and their causes:

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Test reports “Set CHROME_BIN or install Chrome/Chromium” | No recognized Chrome binary was found locally or via PATH. | Export `CHROME_BIN` or install Google Chrome/Chromium. |
| “Timed out waiting for Trunk gallery” | Trunk failed to start or could not bind `:4187`. | Ensure the port is free and Trunk is available in PATH. |
| “Timed out waiting for Chrome DevTools protocol” | Headless Chrome did not launch or CDP refused binding. | Check Chrome headless flags, sandbox permissions, and temporary profile creation. |
| “Chrome opened the gallery page” fails | No CDP target matched `/gallery`. | Verify navigation succeeded and the page is loaded before target enumeration. |
| Skeleton shimmer assertion fails | CSS keyframe hash or generated animation name changed. | Compare `animation-browser-evidence.json` against upstream Twenty 2.61.0 expectations. |
| Toast pauses too long or never resumes | Interaction timing or requestAnimationFrame sequencing changed. | Review toast auto-dismiss and focus/pause logic; inspect `toastPause` and `toastExit` evidence. |
| Tooltip or popover is inside `.gallery` | Portal mount location changed. | Confirm the element is detached from `.gallery` and attached to `document.body`. |
| Element remains after exit animation | Lifecycle markers were removed before unmount or transition listeners broke. | Inspect `data-ending-style` state and `pointer-events`/`inert` assertions for the specific component. |
| Reduced-motion run passes but normal-motion fails (or vice versa) | Motion-specific stylesheet path differs between environments. | Compare `normalMotion` versus `reducedMotion` sections of the evidence file. |
| Rendered DOM parse panics | Serialized HTML is malformed or contains unsupported constructs. | Fix the renderer’s HTML output; the parser treats malformed markup as a hard error. |

The checklist notes three reliability improvements surfaced during stabilization: dialog backdrop stacking, sampling after the enter fade settles before outside-click hit testing, and removing stale gallery-specific dialog overrides that could never match portal-mounted DOM.

**Section sources**
- [test-animation-browser.mjs:22-104](file://rust/tools/test-animation-browser.mjs#L22-L104)
- [test-animation-browser.mjs:197-493](file://rust/tools/test-animation-browser.mjs#L197-L493)
- [rendered_dom.rs:32-65](file://rust/crates/front-app/src/rendered_dom.rs#L32-L65)
- [animation-browser-checklist-2.61.0.md:41-124](file://rust/parity/ui/animation-browser-checklist-2.61.0.md#L41-L124)

## Conclusion
The animation parity lane is a practical shift from loose UI diff gates to deterministic browser-driven validation. The harness exercises real rendered DOM through Chrome DevTools Protocol, enforces complete entry/exit lifecycles using `data-starting-style` and `data-ending-style`, and compares computed style state instead of relying only on higher-level parity gates. Evidence is persisted for review and automation, while the shared rendered DOM parser maintains consistency with Rust-side HTML verification work. Together, they provide a clearer contract for animation stability: overlays must enter, settle, exit safely, become inert, and remove themselves, regardless of whether they live inside or outside the main gallery.