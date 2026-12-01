# Component Composition Patterns

<cite>
**Referenced Files in This Document**
- [lib.rs](file://rust/crates/front-ui/src/lib.rs)
- [gallery.rs](file://rust/crates/front-ui/src/gallery.rs)
- [overlay_support.rs](file://rust/crates/front-ui/src/components/overlay_support.rs)
- [dialog.rs](file://rust/crates/front-ui/src/components/dialog.rs)
- [popover.rs](file://rust/crates/front-ui/src/components/popover.rs)
- [tooltip.rs](file://rust/crates/front-ui/src/components/tooltip.rs)
- [toast.rs](file://rust/crates/front-ui/src/components/toast.rs)
- [menu.rs](file://rust/crates/front-ui/src/components/menu.rs)
- [side_panel.rs](file://rust/crates/front-ui/src/components/side_panel.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Testing Strategy](#testing-strategy)
9. [Guidelines for Consistent Overlays and Panels](#guidelines-for-consistent-overlays-and-panels)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document explains how the Nudge UI library composes advanced interactive overlays, shared focus behaviors, z-index awareness, and demonstration/testing infrastructure. The UI library is a Leptos-based component system where:

- Overlay-aware components such as modal dialogs, popovers, tooltips, menus, toasts, and side panels share behavior through an `overlay_support` utility.
- Children-based composition uses Leptos `ChildrenFn`, `Children`, typed children functions, and slot props rather than a single monolithic API.
- A gallery renders all primitives so they can be visually inspected and unit-tested through server-rendered HTML assertions.
- Cross-cutting concerns like escape dismissal, focus trapping, scroll locking, background hiding, portal rendering, and overlay stacking are centralized.

The goal is to help readers understand the underlying architecture, follow consistent patterns when building new overlays, and learn testing strategies that keep complex interactions reliable.

## Project Structure
At runtime, the front-end UI lives under the Rust crate `front-ui`. The public surface exposes:

- A top-level module exposing components, icons, tokens, and the gallery.
- A component directory containing each primitive and interaction primitive.
- Shared utilities such as the overlay support layer.
- A gallery module driving both light and dark visual demos.

```mermaid
graph TB
  Root["front-ui crate"] --> Lib["Library entry<br/>exports modules"]
  Lib --> Components["components module"]
  Components --> Dialog["dialog.rs"]
  Components --> Popover["popover.rs"]
  Components --> Tooltip["tooltip.rs"]
  Components --> Toast["toast.rs"]
  Components --> Menu["menu.rs"]
  Components --> SidePanel["side_panel.rs"]
  Components --> OverlaySupport["overlay_support.rs"]
  Lib --> Gallery["gallery.rs"]
```

**Diagram sources**
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [gallery.rs:1-60](file://rust/crates/front-ui/src/gallery.rs#L1-L60)

**Section sources**
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)

## Core Components
The most important composition targets are the overlay-aware components and their shared support layer:

| Component | Purpose | Composition pattern | Shared overlay behavior |
|---|---|---|---|
| Modal / dialog | Centered or full-screen content with title, description, body, optional footer | `title`, optional `description`, main `children`, optional `footer` children slot | Focus trap, escape dismiss, scroll lock, background inerting, overlay stack, portal render |
| Popover | Contextual floating panel anchored to a trigger element | Trigger view, child content function, placement, controlled `open` or `default_open` | Portal render, overlay ID tracking, click/focus outside handling, resize/scroll repositioning, focus return |
| Tooltip | Lightweight inline annotation without global overlay stack management | Fixed positional container, optional title, description, icon, controlled `open` prop | Semantic tooltip role, side positioning, does not use overlay stack or focus trap |
| Toast | Notification viewport and notification items | Viewport container and individual `Toast` nodes; optional actions via children | Animated entrance, tone mapping, aria label for notifications region |
| Menu | Keyboard-driven menu selection over data items | Static list of `MenuItemDef`; optional header group and group label | Escape dismissal, arrow navigation, typeahead lookup, optional click-outside close |
| Side panel and navigation drawer | Persistent left-area layout regions | Slot-based `children`, width constraints, collapsed state for drawer | Layout constraints and dimensions; not part of overlay z-index stack |

**Section sources**
- [dialog.rs:17-120](file://rust/crates/front-ui/src/components/dialog.rs#L17-L120)
- [popover.rs:26-105](file://rust/crates/front-ui/src/components/popover.rs#L26-L105)
- [tooltip.rs:1-45](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L45)
- [toast.rs:1-120](file://rust/crates/front-ui/src/components/toast.rs#L1-L120)
- [menu.rs:1-95](file://rust/crates/front-ui/src/components/menu.rs#L1-L95)
- [side_panel.rs:9-169](file://rust/crates/front-ui/src/components/side_panel.rs#L9-L169)

## Architecture Overview
The overlay architecture separates presentation from cross-cutting lifecycle behavior:

```mermaid
graph TB
  Consumer["Component consumers<br/>app pages and gallery"] --> DialogComp["Modal/Dialog"]
  Consumer --> PopoverComp["Popover"]
  Consumer --> MenuComp["Menu"]
  Consumer --> ToastComp["ToastViewport + Toast"]
  DialogComp --> OverlaySupport["overlay_support.rs"]
  PopoverComp --> OverlaySupport
  MenuComp --> OverlaySupport
  ToastComp --> Styling["CSS constants<br/>z-index and semantic classes"]
  OverlaySupport --> Window["DOM window/document"]
  OverlaySupport --> Portal["Leptos Portal"]
  OverlaySupport --> DOM["Body/inert/aria-hidden"]
```

**Diagram sources**
- [dialog.rs:1-60](file://rust/crates/front-ui/src/components/dialog.rs#L1-L60)
- [popover.rs:1-35](file://rust/crates/front-ui/src/components/popover.rs#L1-L35)
- [menu.rs:1-35](file://rust/crates/front-ui/src/components/menu.rs#L1-L35)
- [overlay_support.rs:1-40](file://rust/crates/front-ui/src/components/overlay_support.rs#L1-L40)

Key responsibilities:

- `overlay_support.rs` manages:
  - Overlay IDs and stack ordering.
  - Top-overlay signals used by components to decide whether event handlers should run.
  - Portal rendering in web builds and pass-through rendering otherwise.
  - Focus discovery, autofocus preference, focus traps, focus restoration.
  - Scroll lock coordination with a counter.
  - Hiding and restoring non-active body siblings with `inert` and `aria-hidden`.
  - Editing target detection to avoid accidental escape dismissal inside editable input.

- Individual components provide user-facing contracts (`children`, slots, props) and invoke overlay support only where needed.

**Section sources**
- [overlay_support.rs:34-62](file://rust/crates/front-ui/src/components/overlay_support.rs#L34-L62)
- [overlay_support.rs:108-162](file://rust/crates/front-ui/src/components/overlay_support.rs#L108-L162)
- [overlay_support.rs:212-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L212-L354)

## Detailed Component Analysis

### Overlay Support Layer
The overlay support layer is the shared foundation for all top-level interactive overlays. It exposes both low-level helpers and higher-level coordination for portals, focus, scrolling, and modal background concealment.

```mermaid
classDiagram
  class OverlaySupport {
    +next_overlay_id() u64
    +push_overlay(id)
    +remove_overlay(id)
    +is_top_overlay(id) bool
    +overlay_top_signal(id) SignalBool
    +portal(children) AnyView
    +focusable_elements(container) HtmlElementList
    +focus_first(container)
    +trap_focus(event, container)
    +restore_focus(previous)
    +hide_modal_background(id, popup)
    +restore_modal_background(id)
    +acquire_scroll_lock()
    +release_scroll_lock()
    +keyboard_key(event) OptionString
    +is_editable_target(target) bool
  }
```

Important implementation characteristics:

- **Portal abstraction**: In WebAssembly builds, overlay content is rendered through Leptos `Portal`; in non-wasm targets, it simply returns the children function result. This makes tests portable while keeping browser-side behavior precise.
- **Global overlay stack**: An atomic counter generates unique overlay IDs. A thread-local vector stores ordered overlay IDs, and a custom DOM event notifies observers whether a given ID is at the top.
- **Focus traversal**: It gathers accessible elements using a selector for links, buttons, inputs, selects, textareas, iframes, embedded objects, content-editable elements, and explicit `tabindex`. Visible and reachable elements are filtered through connection, geometry, attribute checks, hidden styles, inert ancestors, disabled fieldsets, and negative tabindex values.
- **Focus trap**: On Tab and Shift-Tab, focus cycles between the first and last focusable element inside the container. If no focusable elements exist, focus returns to the container.
- **Background containment**: When a modal becomes top overlay, every body sibling except its own root container receives `aria-hidden="true"` and `inert`. Later backgrounds restore previous attributes while ensuring deeper nested overlays remain hidden until the top one closes.
- **Scroll lock**: Uses a reference-counted atomic counter to add or remove a global scroll lock on the `<body>` once per acquisition/release pair.

```mermaid
flowchart TD
  Start(["Modal opens"]) --> GetPreviousFocus["Record previously focused element"]
  GetPreviousFocus --> PushOverlay["Push overlay ID onto stack"]
  PushOverlay --> AcquireScroll["Acquire scroll lock"]
  AcquireScroll --> EnterAnimation{"Entered animation?"}
  EnterAnimation -->|No| WaitFrame["Wait next animation frame"]
  WaitFrame --> SetEntered["Set entered flag"]
  EnterAnimation -->|Yes| FocusFirst["Focus first reachable element"]
  FocusFirst --> HideBackground["Hide other body backgrounds"]
  HideBackground --> End(["Ready"])
```

**Diagram sources**
- [overlay_support.rs:212-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L212-L354)
- [dialog.rs:68-120](file://rust/crusta/front-ui/src/components/dialog.rs#L68-L120)

**Section sources**
- [overlay_support.rs:1-106](file://rust/crates/front-ui/src/components/overlay_support.rs#L1-L106)
- [overlay_support.rs:108-162](file://rust/crates/front-ui/src/components/overlay_support.rs#L108-L162)
- [overlay_support.rs:212-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L212-L354)

### Dialog and Modal Pattern
The `Modal`/`Dialog` component is the canonical overlay consumer. Its responsibilities include controlled vs internal open state, size tokens, portalized markup, keyboard handling, focus trapping, escape dismissal, scroll locking, background concealment, and cleanup.

```mermaid
sequenceDiagram
  participant App as "App or Gallery"
  participant Modal as "Modal component"
  participant Support as "overlay_support"
  participant DOM as "Browser DOM"

  App->>Modal: set open=true
  Modal->>Support: next_overlay_id()
  Modal->>DOM: record active element
  Modal->>Support: push_overlay(id)
  Modal->>Support: acquire_scroll_lock()
  Note over Modal: Mount and wait for enter animation
  Modal->>Support: is_top_overlay(id)
  alt Top overlay
    Modal->>Support: focus_first(popup)
    Modal->>Support: hide_modal_background(id, popup)
  end
  App->>Modal: keydown Escape
  Modal->>Modal: request_close(false)
  Modal->>Support: remove_overlay(id)
  Modal->>Support: release_scroll_lock()
  Modal->>Support: restore_modal_background(id)
  Modal->>Support: restore_focus(previous)
```

**Diagram sources**
- [dialog.rs:60-199](file://rust/crates/front-ui/src/components/dialog.rs#L60-L199)
- [dialog.rs:201-310](file://rust/crates/front-ui/src/components/dialog.rs#L201-L310)
- [overlay_support.rs:212-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L212-L354)

Composition pattern highlights:

- `children` provides the dialog body.
- Optional `footer` accepts children.
- Controlled open state supports both `open` signal and internal state plus `on_open_change`.
- The markup includes a viewport wrapper, backdrop, dialog popup with ARIA roles and identifiers, header/title, optional description, body, and footer.
- Non-wasm builds still render minimal semantics, but overlay-specific side effects are conditionally compiled.

**Section sources**
- [dialog.rs:17-67](file://rust/crates/front-ui/src/components/dialog.rs#L17-L67)
- [dialog.rs:68-199](file://rust/crates/front-ui/src/components/dialog.rs#L68-L199)
- [dialog.rs:201-L310](file://rust/crates/front-ui/src/components/dialog.rs#L201-L310)

### Popover Pattern
The popover is a flexible overlay anchored to a trigger. Unlike a modal, it does not automatically hide surrounding page content with inert semantics. Instead, it registers itself in the overlay stack, positions itself relative to the trigger, handles outside clicks and focus loss, repositions on resize/scroll, and restores focus on close unless the user explicitly navigated away.

```mermaid
sequenceDiagram
  participant Trigger as "Trigger element"
  participant Popover as "Popover"
  participant Support as "overlay_support"
  participant Window as "Window/document"

  Trigger->>Popover: click or toggle
  Popover->>Support: next_overlay_id()
  Popover->>Support: push_overlay(id)
  Popover->>Window: request_animation_frame
  Popover->>Window: compute anchor and viewport bounds
  Popover->>Popover: position fixed left/top with side/align
  Popover->>Support: is_top_overlay(id)
  alt Top overlay
    Popover->>Support: focus_first(content)
  end
  Window->>Popover: resize or scroll
  Popover->>Popover: recalculate position
  Window->>Popover: click outside or focus leaves
  Popover->>Popover: request_close(false)
  Popover->>Support: remove_overlay(id)
  Popover->>Support: restore_focus(previous)
```

**Diagram sources**
- [popover.rs:190-L340](file://rust/crates/front-ui/src/components/popover.rs#L190-L340)
- [popover.rs:340-L515](file://rust/crates/front-ui/src/components/popover.rs#L340-L515)
- [popover.rs:516-L606](file://rust/crates/front-ui/src/components/popover.rs#L516-L606)

Behavioral notes:

- Placement strings cover all sides and alignments.
- Content is rendered through the portal helper.
- Outside click and focus-in listeners guard against accidental closures only when the popover is the top overlay.
- Escape key dismisses the top overlay.
- Resizing and scrolling trigger recomputation of fixed coordinates.
- The component is either fully mounted in the portal or replaced by a hidden span.

**Section sources**
- [popover.rs:1-L189](file://rust/crates/front-ui/src/components/popover.rs#L1-L189)
- [popover.rs:190-L340](file://rust/crates/front-ui/src/components/popover.rs#L190-L340)
- [popover.rs:341-L515](file://rust/crates/front-ui/src/components/popover.rs#L341-L515)
- [popover.rs:516-L606](file://rust/crates/front-ui/src/components/popover.rs#L516-L606)

### Tooltip Pattern
Tooltips are lightweight annotations that do not participate in the global overlay stack. They provide a positioned container, optional title/description/icon, semantic tooltip role, and CSS-driven appearance.

Key aspects:

- `TooltipSide` maps to string directions.
- Title and description are preferred over the fallback `content`.
- `data-open` indicates visibility.
- No escape handling, focus trapping, portal, or z-index management is implemented directly here; positioning belongs to the caller or CSS.

**Section sources**
- [tooltip.rs:1-126](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L126)

### Toast Pattern
Toast support provides a globally visible notification region and animated toast items. Toasts have strong semantic structure and accessible labels.

Notable aspects:

- `ToastViewport` declares a notification region with an explicit z-index and accessibility label.
- `ToastTone` encodes color, icon name, aria label, alertness, and countdown tint for info, success, warning, and error states.
- Toast entries animate opacity, transform, and grid row height into view on the next animation frame.
- The structure separates title, description, body, actions, progress/countdown, and dismiss control.

**Section sources**
- [toast.rs:1-160](file://rust/crates/front-ui/src/components/toast.rs#L1-L160)
- [toast.rs:161-L240](file://rust/crates/front-ui/src/components/toast.rs#L161-L240)

### Menu Pattern
Menus provide structured keyboard navigation and optional typeahead lookup across static item definitions. Menus also coordinate close-on-click-outside and close-on-focus-outside behavior when provided with an external trigger reference.

Highlights:

- Items expose label, selected, disabled, accent, and optional icon.
- Navigation supports Home/End/ArrowUp/ArrowDown wrapping around enabled items.
- Typeahead accumulates up to two keystrokes within 500 ms.
- Escape closes; Shift-Tab closes; normal Tab leaves the overlay naturally.
- Editable target detection avoids triggering typeahead while inside active inputs.
- Selected mode changes item roles to radio-style semantics.

```mermaid
flowchart TD
  KeyPress["Keyboard input in menu"] --> EscapeCheck{"Escape?"}
  EscapeCheck -->|Yes| Close["Close and possibly restore focus"]
  EscapeCheck -->|No| ShiftTabCheck{"Shift+Tab?"}
  ShiftTabCheck -->|Yes| Close
  ShiftTabCheck -->|No| ArrowCheck{"ArrowUp or ArrowDown?"}
  ArrowCheck -->|Yes| NextItem["Find next enabled item"]
  NextItem --> FocusItem["Move focus and update highlighted index"]
  ArrowCheck -->|No| TypeaheadCheck{"Single non-whitespace character?"}
  TypeaheadCheck -->|No| Ignore["Ignore modifier or unknown key"]
  TypeaheadCheck -->|Yes| MatchTypeahead["Find matching prefix or repeated prefix"]
  MatchTypeahead --> FocusMatched["Move focus to matched item"]
```

**Diagram sources**
- [menu.rs:275-L420](file://rust/crates/front-ui/src/components/menu.rs#L275-L420)
- [overlay_support.rs:175-L188](file://rust/crates/front-ui/src/components/overlay_support.rs#L175-L188)

**Section sources**
- [menu.rs:1-L120](file://rust/crates/front-ui/src/components/menu.rs#L1-L120)
- [menu.rs:201-L275](file://rust/crates/front-ui/src/components/menu.rs#L201-L275)
- [menu.rs:276-L563](file://rust/crates/front-ui/src/components/menu.rs#L276-L563)

### Side Panel and Navigation Drawer
These are structural layout components rather than dynamic modal-like overlays.

- `AppHeader` has a fixed block height and slotted content.
- `SidePanel` asserts width constraints, toggles wrapper width, keeps aside width constant, and renders a header area plus slotted content.
- `NavigationDrawer` collapses and expands based on a boolean, sets aria labeling, and supports slotted navigation children.

These components integrate well with application shell layouts but do not rely on overlay stack, scroll locking, or focus trapping.

**Section sources**
- [side_panel.rs:9-L169](file://rust/crates/front-ui/src/components/side_panel.rs#L9-L169)

## Dependency Analysis
The components form a layered dependency graph where overlay-aware components depend on shared `overlay_support` utilities:

```mermaid
graph LR
  Dialog["dialog.rs"] --> OS["overlay_support.rs"]
  Popover["popover.rs"] --> OS
  Menu["menu.rs"] --> OS
  Tooltip["tooltip.rs"] --> None1["no overlay stack"]
  Toast["toast.rs"] --> None2["no overlay stack"]
  SidePanel["side_panel.rs"] --> None3["layout only"]
```

Coupling observations:

- `dialog.rs`, `popover.rs`, and `menu.rs` import `overlay_support` helpers for portal rendering, overlay stack management, focus handling, and keyboard key inspection.
- `popover.rs` additionally imports window/document helpers to compute placement and attach resize/scroll listeners.
- `tooltip.rs`, `toast.rs`, and `side_panel.rs` depend mainly on shared styling helpers, icons, or layout constants.
- The `gallery.rs` file depends on many exported components to compose a demo dashboard.
- The crate's `lib.rs` is a thin exporter and version/metadata holder.

Potential circular risks are avoided because shared behavior lives in `overlay_support` while concrete components only consume, never modify the shared state machine directly beyond well-defined push/remove operations.

**Section sources**
- [dialog.rs:1-L60](file://rust/crates/front-ui/src/components/dialog.rs#L1-L60)
- [popover.rs:1-L35](file://rust/crates/front-ui/src/components/popover.rs#L1-L35)
- [menu.rs:1-L35](file://rust/crates/front-ui/src/components/menu.rs#L1-L35)
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)

## Performance Considerations
Practical guidance derived from implementation details:

- Avoid unnecessary portal creation and re-renders by controlling open state at the call site whenever possible.
- For popovers, prefer throttled or debounced positioning logic at the application layer if dozens of popovers move simultaneously; currently, popovers recompute on `resize` and `scroll`.
- Use scroll locks judiciously: modals already manage them through the overlay stack; adding another top-level overlay should follow the same acquire/release contract.
- Focus traversal can be expensive on deeply nested trees; keep overlay content reasonably scoped to avoid querying large DOM sections repeatedly.
- Toast animations run on the animation frame after mount. Do not spam toast instances aggressively without limiting concurrency in the hosting app.
- Gallery rendering performs full SSR to HTML for tests. In real applications, keep example lists small and avoid heavy data transforms during initial gallery mounts.

[No sources needed since this section provides general guidance]

## Testing Strategy
Testing covers component rendering, accessibility attributes, gallery coverage, token validity, and interaction guarantees.

### Gallery-Based Integration Tests
The gallery renders both light and dark scopes and asserts:

- Presence of the app header.
- Primitive presence: buttons, chips, tags, select, textarea, checkbox, switch, badge, separator.
- Tabs, avatars, menu items, modal titles, side panels, tooltips, breadcrumbs.
- Popover linkage and collapsible content.
- Toast presence and table action feedback.
- Inline icon count.
- Table slot rows, sort headers, selection controls.
- Absence of HTML comments in rendered output.
- Generated CSS file prefixes for light and dark sheets.

This approach validates visual composition and a broad subset of accessibility markers in one stable test.

**Section sources**
- [gallery.rs:440-L490](file://rust/crates/front-ui/src/gallery.rs#L440-L490)

### Unit-Level Assertions
Each component tests expected markup contracts:

| Component | What is verified |
|---|---|
| Dialog | Roles, viewport/popbackdrop/header/body/footer classes, size tokens, aria-labelledby/describedby, mounted behavior, default size, footer slot. |
| Popover | Trigger button semantics, expanded state, controlled/uncontrolled builder usage, aria-controls, link to content, default placement, closed unmount behavior. |
| Tooltip | Positioner and popup classes, tooltip role, background/color tokens, fallback title/content behavior, open marker. |
| Toast | Tone mapping, viewport structure, animation calls, title-only versus title-plus-body rendering. |
| Menu | Role assignments, selection mode, disabled and accent attributes, group labels, header slot, arrow/typeahead indexing. |
| Side panel | Width constraints, open/closed styles, collapsed drawer, header height. |

Best practices when extending these patterns:

- Add assertions for ARIA roles, states, labels, and data attributes.
- Verify default behaviors separately from controlled behaviors.
- Keep SSR tests simple by using `IntoView::to_html`, avoiding real browser events.
- Use panics or catch-unwind checks to prove unsafe invariants, such as invalid widths.
- Validate generated token names against actual CSS files where design tokens are central.

**Section sources**
- [dialog.rs:312-L386](file://rust/crates/front-ui/src/components/dialog.rs#L312-L386)
- [popover.rs:560-L615](file://rust/crates/front-ui/src/components/popover.rs#L560-L615)
- [tooltip.rs:87-L126](file://rust/crates/front-ui/src/components/tooltip.rs#L87-L126)
- [menu.rs:470-L563](file://rust/crates/front-ui/src/components/menu.rs#L470-L563)
- [side_panel.rs:138-L169](file://rust/crates/front-ui/src/components/side_panel.rs#L138-L169)

## Guidelines for Consistent Overlays and Panels
When building new overlay-related components, follow these rules to keep behavior aligned with existing components:

### Z-Index and Stacking
- Use `next_overlay_id()` to register the overlay before opening.
- Call `push_overlay` on first open and `remove_overlay` on final close or cleanup.
- Use `overlay_top_signal` to gate escape key and focus behavior so nested overlays can manage their own scope.
- Avoid hardcoded overlapping z-index magic across unrelated components; rely on overlay state and documented z-index anchors such as toast viewport z-index.

### Focus Handling
- Save the previously focused element before opening.
- After entering animation, focus the first focusable element inside the overlay.
- Implement focus trapping for modal-like interfaces.
- Restore focus only when the user did not intentionally navigate away.
- Use `is_editable_target` before triggering overlay-specific keystroke logic, especially for typeahead.

### Escape and Click-OutSIDE Dismissal
- Handle Escape only when the component is the top overlay.
- Stop propagation so lower overlays do not close prematurely.
- For click-outside handling, treat both the root container and content as safe zones.
- Close gracefully on focus leaving interactive regions when appropriate.

### Portal and Mount Semantics
- Render overlay content through `overlay_portal` to ensure predictable DOM context.
- Maintain a `mounted` signal to delay removal until transitions finish.
- Replace removed overlays with hidden placeholders to avoid layout shifts.

### Loading States and Graceful Degradation
- Prefer controlled open state with optimistic internal state when network actions occur.
- Show loading placeholders inside the portal content rather than blocking the overlay stack.
- Ensure that failed asynchronous open/close paths still call cleanup methods to prevent leaks of scroll locks, overlay IDs, or event listeners.
- Fallback content must preserve semantic roles even when interactive parts are unavailable.

### Panel and Drawer Consistency
- Enforce width or size constraints early.
- Separate layout state from modal overlay state.
- Always expose semantic roles or labels where the panel acts as navigation or navigation-equivalent content.

[No sources needed since this section aggregates established patterns from the analyzed components]

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Escape key closes multiple layers unexpectedly | Missing `is_top_overlay` check | Gate escape handlers behind top-overlay queries. |
| Focus moves out of dialog | Focus trap not applied or container lacks focusable elements | Apply `trap_focus` and ensure focusable content exists, or allow container focus fallback. |
| Background remains inert after closing | Cleanup path not called or nested overlay interference | Ensure `remove_overlay`, `release_scroll_lock`, and `restore_modal_background` run on close or cleanup. |
| Page scrolls while overlay is open | Multiple acquisitions/releases mismatch | Treat scroll locks as reference-counted; balance `acquire_scroll_lock` and `release_scroll_lock`. |
| Popover appears offscreen | Resize/scroll listener missing or computed bounds incorrect | Attach resize and scroll listeners and clamp left/top within viewport padding. |
| Typeahead triggers inside an input | Editable target check missing | Wrap key handler with `is_editable_target`. |
| Toast region not announced to assistive technology | Missing region role or label | Use toast viewport with `role="region"` and aria label. |
| Panel width causes runtime panic in tests | Width outside min/max constraint | Clamp or validate width before rendering, or intentionally assert failure when testing constraint validation. |

**Section sources**
- [dialog.rs:120-L200](file://rust/crates/front-ui/src/components/dialog.rs#L120-L200)
- [overlay_support.rs:108-L162](file://rust/crates/front-ui/src/components/overlay_support.rs#L108-L162)
- [overlay_support.rs:212-L354](file://rust/crates/front-ui/src/components/overlay_support.rs#L212-L354)
- [popover.rs:340-L515](file://rust/crates/front-ui/src/components/popover.rs#L340-L515)
- [menu.rs:420-L470](file://rust/crates/front-ui/src/components/menu.rs#L420-L470)
- [toast.rs:120-L200](file://rust/crates/front-ui/src/components/toast.rs#L120-L200)
- [side_panel.rs:100-L137](file://rust/crates/front-ui/src/components/side_panel.rs#L100-L137)

## Conclusion
The Nudge UI library demonstrates a clean separation between presentation and shared overlay infrastructure. The shared `overlay_support` module encapsulates browser concerns like portal rendering, focus handling, scroll locking, and overlay stack coordination, while concrete components such as modal dialogs, popovers, menus, and toasts implement domain-specific user contracts and UX flows. Tooltips and layout panels occupy related but distinct roles: tooltips emphasize lightweight annotations, while side panels and drawers handle persistent layout regions.

By following consistent composition patterns through Leptos children and slots, maintaining strict overlay lifecycle contracts, and validating interactions with both visual galleries and component-level assertions, the library achieves maintainability and predictable user experiences. New overlay components should inherit the same responsibilities: safe focus management, top-overlay awareness, graceful cleanup, portal rendering, accessible markup, and tested interactions.