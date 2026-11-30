# Animation parity browser checklist

Upstream: Twenty CRM 2.61.0 at `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`, checked out at `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0`. Paths below are relative to that checkout; module paths identify the source behavior.
Local target: Nudge `/gallery` served from the `feature/animation-parity` worktree.
Inventory: [animation-inventory-2.61.0.md](animation-inventory-2.61.0.md), 40 blocks across 39 unique names and 960 animation, transition, reduced-motion, and declarative motion lines.

This checklist records the browser evidence needed to compare computed styles and animation timelines. Collect the samples in the browser devtools console with reduced motion both disabled and enabled. Compare the CSS property tuple and frame elapsed times, not screenshots alone.

Run `node rust/tools/test-animation-browser.mjs` to start the Rust gallery in Trunk, open a fresh headless Chrome profile, and execute the live lifecycle assertions against the portal DOM and computed styles. The passing run writes the captured values to [animation-browser-evidence.json](animation-browser-evidence.json). Set `CHROME_BIN` if Chrome is not at the standard macOS path.

## Computed style and frame capture

For each opened element, record these values before interaction, on the first animation frame, at half duration, and at completion:

```js
const readMotion = (element) => {
  const style = getComputedStyle(element);
  return {
    time: performance.now(),
    animationName: style.animationName,
    animationDuration: style.animationDuration,
    animationDelay: style.animationDelay,
    animationTimingFunction: style.animationTimingFunction,
    animationFillMode: style.animationFillMode,
    transitionProperty: style.transitionProperty,
    transitionDuration: style.transitionDuration,
    transitionDelay: style.transitionDelay,
    transitionTimingFunction: style.transitionTimingFunction,
    transform: style.transform,
    transformOrigin: style.transformOrigin,
    opacity: style.opacity,
    pointerEvents: style.pointerEvents,
    zIndex: style.zIndex,
  };
};
```

To record the transition frames, call `readMotion` for the actual element once per `requestAnimationFrame` from the opening/closing click through the expected duration plus 50 ms. Save the returned rows with the browser version, viewport size, color scheme, and `matchMedia('(prefers-reduced-motion: reduce)').matches`.

## Observed local browser evidence

Collected from actual click, mouse-enter/leave, and focus-capable DOM interactions in headless Chrome 158.0.8127.88 at 1280×900. The normal-motion run reported `prefers-reduced-motion: false`.

| Interaction/frame | Observed computed style |
|---|---|
| Popover open, first sampled frame | opacity 0; transition `opacity 0.15s ease-out`; pointer-events none; z-index 2147483647 |
| Popover open, about 75 ms | opacity 0.488723; same 150 ms `ease-out` transition; pointer-events auto |
| Popover open, about 175 ms | opacity 1 |
| Popover close, about 75 ms | opacity 0.843550; transition `opacity 0.15s ease-in`; pointer-events none |
| Popover close, after about 175 ms | node removed |
| Collapsible close, about 150 ms | opacity 0.5; transition properties `height, opacity`; durations `0.3s, 0.3s`; timing `ease-in-out, ease-in-out` |
| Collapsible close, after about 325 ms | hidden |
| Dialog close, about 150 ms | opacity 0.376993; transition `opacity 0.3s ease-out`; pointer-events none |
| Dialog close, after about 325 ms | node removed |
| Toast on the gallery | main toast countdown has animation name `_toastCountdown_1vuo8_1`, duration `5s`, timing `linear`, fill `forwards` |
| One-second auto-dismiss toast while its dismiss button has focus | after 1.2 s the toast remains mounted and countdown is paused; moving focus away resumes the remaining duration tracked with `performance.now()`; resume-to-removal is about 1.43 s including its 500 ms exit |
| Select open, portal target | `position: fixed`, parent chain reaches `document.body`, `closest('.gallery')` is null, z-index 2147483647 |
| Select close, about 75 ms | `data-state="closed"`, `data-ending-style` present, opacity 0, pointer-events none, `inert` true, node removed after the 150 ms exit |
| Tooltip open, portal target | `position: fixed`, attached to `document.body`, outside `.gallery`, transition durations `0.15s, 0.15s` |
| Popover open, portal target | `position: fixed`, attached to `document.body`, outside `.gallery`, transition `opacity 0.15s` |
| Toast dismiss click | item `inert` true, `aria-hidden="true"`, pointer-events none, transition durations `0.5s, 0.5s, 0.5s`, `document.activeElement` is the `.t-toast-viewport` region, node removed after 500 ms |
| Dialog open, first frame | `data-starting-style` present at insertion, opacity below 1, transition `opacity 0.3s ease-out` |
| Dialog open, settled | opacity 1, `data-starting-style` removed, `elementFromPoint` at the popup centre resolves inside `.t-dialog-popup` |
| Dialog inside click | real mouse press/release at the popup centre leaves the dialog mounted with opacity 1 and no `data-ending-style` |
| Dialog outside click | `elementFromPoint(2, 2)` resolves to `.t-dialog-viewport`, which carries the dismiss handler |
| Dialog close, about 150 ms | opacity 0.376787, `data-ending-style` present, pointer-events none, node removed after the 300 ms exit |
| Backdrop-less dialog open | no `.t-dialog-backdrop` node in the document, `data-backdrop-hidden="true"`, viewport pointer-events `none`, popup pointer-events `auto` |
| Backdrop-less dialog outside click | `elementFromPoint(2, 2)` resolves to `BODY`, so the click reaches the page; the dialog stays mounted at opacity 1 with no `data-ending-style` |
| Backdrop-less dialog Escape | Escape dismisses it: `data-ending-style` present, opacity 0.315142 mid-ramp, node removed after the exit |
| Skeleton shimmer, animated | animation name `_skeletonShimmer_17v1i_1`, duration `1.5s`, timing `ease-in-out`, iteration `infinite`, first-frame transform `matrix(1, 0, 0, 1, -120, 0)` |
| Side panel width, about 150 ms after open | width `296.406px`, transition `width 0.3s ease` toward `400px` |
| Side panel width, about 150 ms after close | width `32.016px`, transition `width 0.3s ease`, wrapper inert during close |
| Navigation drawer width, about 150 ms after expand | width `175.453px`, transition `width 0.3s ease` from collapsed 48 px toward 220 px |
| Mobile toast viewport at 390×844 | matched mobile rule declares `--toaster-offset: -40px`, inset block start `0px`, inset block end `auto`, inline insets `0px`; Chrome computed style resolves block end to `829px`, with viewport bounds top `0`, left `0`, right `375` |

The portal rows, skeleton frame, toast focus/pause/auto-exit timing, side-panel/drawer frames, and dialog enter/exit pair come from `node rust/tools/test-animation-browser.mjs`, which drives the gallery through Chrome DevTools Protocol, asserts the lifecycle with a `MutationObserver` on `data-starting-style` / `data-ending-style`, and writes the computed-style rows to [animation-browser-evidence.json](animation-browser-evidence.json).

Three things surfaced while making that step reliable, and all are now covered:

- Stacking. `.t-dialog-backdrop` used to be the first child of `.t-dialog-viewport` while `.t-dialog-popup` carried no `position`. A positioned child paints above its non-positioned siblings, so the backdrop covered the dialog and a click on the dialog body dismissed it. Upstream keeps the Backdrop as a sibling that precedes the Viewport (`primitives/surfaces/Dialog/__stories__/DialogExample.tsx:22-23`), letting `z-index: 39` on the backdrop and `40` on the viewport order them correctly, so the port now renders them as siblings and moves the dismiss handler onto the viewport, which is the full-bleed surface.
- Sampling. Reading the popup in the same tick it mounts catches it inside its own enter fade at a near-zero opacity, so the following outside click measured as an instant jump to 0 instead of a 300 ms ramp. The step waits for the enter fade to settle before it clicks.
- Dead gallery overrides. `style.css` carried six `.gallery .t-dialog-*` rules from when the demo rendered inline. Once the dialog routes through a real portal the node is a `document.body` child, which the browser run confirms with `insideGallery: false`, so those selectors can never match and one of them (`display: none` on the backdrop) actively contradicted the parity target. They are removed rather than left as misleading no-ops.

Upstream also carries `.viewport[data-backdrop-hidden='true'] { pointer-events: none }` with `> .popup { pointer-events: auto }` (`primitives/surfaces/internal/Dialog.module.scss:30-35`) for dialogs rendered without a backdrop, where the full-bleed viewport would otherwise swallow every click. `Modal` now takes a `backdrop` prop that emits that state and omits the backdrop element outright, which is what upstream does with `{backdrop && <Dialog.Backdrop />}`; the style module has no `.backdrop[hidden]` rule, so rendering-then-hiding would rely on the browser default stylesheet instead of the port.

With reduced motion emulated in Chrome, the button and switch-thumb computed transition properties are `none` with `0s` duration; the collapsible keeps `height, opacity` properties with `0s` duration; the toast item computes `transition: none`; the toast countdown computes `display: none`; and the tooltip computes `transition: none`. These values match the component-specific upstream reduced-motion rules cited above.

## Interactions with Rust counterparts

| Interaction | Rust selector/state | Expected computed values and timing | Twenty 2.61.0 evidence |
|---|---|---|---|
| Open/close the view or column menu | `.t-menu-root`; `data-starting-style` / `data-ending-style` | opacity 0→1 on open and 1→0 on close; 150 ms, open `ease-out`, close `ease-in`; closed element becomes inert immediately and is removed after 150 ms | `twenty-ui` Popover transition contract in `Popover.module.scss:21-30`; release token values in `theme-light.css:31-34` |
| Open/close Actions popover | `.t-popover-content` | opacity 0→1/1→0; 150 ms `ease-out`/`ease-in`; pointer events stop immediately on close; unmount after 150 ms | `Popover.module.scss:21-30` |
| Open/close select list | `.t-select-popup` | opacity transition 150 ms; `ease-out` entering and `ease-in` exiting; inert and pointer-inactive during exit; unmount after 150 ms | `Select.module.scss:48-77` |
| Open/close dialog | `.t-dialog-popup`, `.t-dialog-backdrop` | opacity transition 300 ms `ease-out` in both directions; close state is inert and pointer-inactive immediately; unmount after 300 ms; popup z-index 40, backdrop 39 | `internal/Dialog.module.scss:1-24,43-69` |
| Open/close command menu | `.command-menu-panel` | transform from `translateX(100%)` to 0; 300 ms with the motion runtime's default `easeInOut` curve, `cubic-bezier(0.42, 0, 0.58, 1)`; z-index 21 under dialog 39/40 | `CommandMenuOpenContainer.tsx:90-104`; `SidePanelAnimationVariants.ts:3-24`; `RootStackingContextZIndices.ts:2-13` |
| Open/close tooltip without exit | `.t-tooltip-popup` | opacity transition 150 ms `ease-out` on open; exit duration 0 ms; positioner z-index is `--t-last-layer-z-index` | `Tooltip.module.scss:1-39` |
| Open/close tooltip with exit | `.t-tooltip-popup[data-with-exit-animation]` | opacity and transform transition 150 ms; transform easing `cubic-bezier(0.2, 0, 0, 1)`; first/last frame offset is `--t-spacing-1` on the opening side; exit remains mounted 150 ms | `Tooltip.module.scss:41-67` |
| Expand/collapse Details | `.t-collapsible-content` | height and opacity transition 300 ms `ease-in-out`; starting/ending height 0 and opacity 0; `prefers-reduced-motion` sets transition duration to 0 s | `Collapsible.module.scss:1-63` |
| Toggle switch | `.t-switch-control`, `.t-switch-thumb` | control background-color and thumb inset-inline-start each transition 300 ms `ease`; reduced motion disables the thumb transition | `Switch.module.scss:14-18,47-65` |
| Hover/focus a menu row | `.t-menu-item`, `.t-list-item-action` | background transition 75 ms `ease`; disabled row transition is `none` | `ListItem.module.scss:1-65` |
| Dismiss or timeout a toast | `.t-toast-item`, `.t-toast-countdown` | grid-template-rows, opacity, transform each transition 500 ms `ease-in-out`; start/end translate is +40 px at desktop and -40 px on mobile; pointer events become none and the item becomes inert at exit; focus moves to the notifications viewport before inert is applied; countdown is linear, forwards, 6000 ms by default, and pauses on hover/focus using a monotonic clock | `Toaster.module.scss:1-53`; `ToastProgress.module.scss:1-24`; `DefaultToastDuration.ts:1` |
| Change a record list background | `.record-table-row`, `.t-table-row` | background-color transition 300 ms with CSS default easing (`ease`) | `ui/layout/table/TableRow.tsx:38-40` |
| Hover a drawer tab and expand the drawer | `.drawer-item`, `.t-navigationDrawer` | background and color 150 ms `ease`; gap and drawer width 300 ms `ease` | `MainNavigationDrawerTab.tsx:44-47`; `ui/navigation/navigation-drawer/NavigationDrawer.tsx:32-52` |
| Toggle drawer width | `.t-navigationDrawer`, `.t-sidePanel-wrapper` | width transition 300 ms with CSS default easing; resizing sets transition to `none` | `ui/navigation/navigation-drawer/NavigationDrawer.tsx:32-52`; `side-panel/SidePanelForDesktop.tsx:29-51` |
| Show the empty records state | `.record-loading [data-empty-state]` | `emptyStateFadeIn` 150 ms `ease`, opacity 0→1; the loading text remains static | `ui/feedback/empty-state/EmptyState.tsx:6-20` |
| Pulse avatar | `.t-avatar-root[data-pulsing]` | `avatarPulsing` 800 ms `ease-in-out`, infinite, alternate; reduced motion sets animation none and opacity 1 | `primitives/data-display/Avatar/Avatar.module.scss:86-104` |
| Shimmer skeleton | `.skeleton[data-animated]::after` | `skeletonShimmer` 1500 ms `ease-in-out`, infinite; transform translateX(-100%)→translateX(100%); reduced motion hides the pseudo-element | `primitives/feedback/Skeleton/Skeleton.module.scss:22-52` |
| Indeterminate progress | `.t-progress-ring[data-indeterminate]`, `.t-progress-bar[data-indeterminate]` | ring 1500 ms linear infinite, from the base -90° rotation to 270°; bar 1500 ms `ease-in-out` infinite from -100% to 400%; reduced motion disables the animation | `primitives/feedback/ProgressRing/ProgressRing.module.scss:11-50`; `ProgressBar/ProgressBar.module.scss:29-71` |

## Reduced-motion pass

1. Enable `prefers-reduced-motion: reduce` in browser devtools and reload `/gallery`.
2. Confirm button, switch thumb, collapsible, toast movement, tooltip transitions, skeleton shimmer, avatar pulse, and indeterminate progress match their component-specific reduced-motion rules.
3. Confirm dialogs, menus, selects, popovers, command panel, and regular side-panel width keep the upstream behavior: their 2.61.0 component sources do not declare a reduced-motion override.
4. Save the computed-style rows and confirm cancelled/removed animations do not retain pointer events or focusable descendants.

## Rust interactions without an upstream comparison target

The current Rust record list and board render links and cards but do not create sortable drag sources, drop targets, or drag overlays. The side-panel record details also do not render upstream `displayOnHover` row actions (`RecordDetailRecordsListItemContainer.tsx:19-36`), and the Rust settings UI has no status/type cell matching `SettingsApplicationTypeOrStatusCell.tsx:7-30`. Do not treat static CSS or forced attributes as interaction evidence; verify these only when the corresponding live interaction is implemented.

The current Rust router also has no onboarding outlet or route-level presence transition. In-panel record navigation swaps loaded data for a loading state immediately, while upstream `SidePanelRouter` keeps route content through a 100 ms delay and 75 ms opacity transition (`SidePanelRouter.tsx:89-94`). Auth logo and title entrance motion, the empty-record state, and side-panel shell open/close are the available page-entry interactions to sample.

Upstream references for those behaviors remain in the complete inventory: `DragDropItemSortableCell.tsx:23-57`, `DragDropItemDropTarget.tsx:19-83`, `RecordCard.tsx:41-63`, `RecordTableCellDragAndDrop.tsx:28-33`, and `RecordDetailRecordsListItemContainer.tsx:19-37`.
