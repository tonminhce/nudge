# Overlay & Navigation Components

<cite>
**Referenced Files in This Document**
- [overlay_support.rs](file://rust/crates/front-ui/src/components/overlay_support.rs)
- [dialog.rs](file://rust/crates/front-ui/src/components/dialog.rs)
- [popover.rs](file://rust/crates/front-ui/src/components/popover.rs)
- [menu.rs](file://rust/crates/front-ui/src/components/menu.rs)
- [tooltip.rs](file://rust/crates/front-ui/src/components/tooltip.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Accessibility Reference](#accessibility-reference)
10. [Conclusion](#conclusion)

## Introduction
This document explains the overlay and navigation layer used by the front-end application: `Modal`, `Popover`, `Menu`, `Tooltip`, and their shared `OverlaySupport` utilities. These components share lifecycle concerns such as DOM portal mounting, z-index coordination through an overlay stack, focus management, scroll locking, click-outside dismissal, keyboard interaction, and ARIA attributes.

The documentation is organized for both developers building with Leptos and contributors who need to extend or troubleshoot the overlay system.

## Project Structure
The relevant source files live under the UI crate’s component directory.

```mermaid
graph TB
    UI["front-ui<br/>component layer"]
    OS["overlay_support.rs<br/>shared overlay lifecycle"]
    D["dialog.rs<br/>Modal"]
    P["popover.rs<br/>Popover"]
    M["menu.rs<br/>Menu"]
    T["tooltip.rs<br/>Tooltip"]
    APP["front-app<br/>example usage"]
    RI["record_index.rs<br/>uses Modal and Menu"]

    UI --> OS
    UI --> D
    UI --> P
    UI --> M
    UI --> T
    APP --> D
    APP --> M
    RI --> D
    RI --> M
```

**Diagram sources**
- [overlay_support.rs:1-80](file://rust/crates/front-ui/src/components/overlay_support.rs#L1-L80)
- [dialog.rs:1-40](file://rust/crates/front-ui/src/components/dialog.rs#L1-L40)
- [popover.rs:1-30](file://rust/crates/front-ui/src/components/popover.rs#L1-L30)
- [menu.rs:1-25](file://rust/crates/front-ui/src/components/menu.rs#L1-L25)
- [tooltip.rs:1-16](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L16)
- [record_index.rs:26-30](file://rust/crates/front-app/src/record_index.rs#L26-L30)

**Section sources**
- [overlay_support.rs:1-80](file://rust/crates/front-ui/src/components/overlay_support.rs#L1-L80)
- [dialog.rs:1-40](file://rust/crates/front-ui/src/components/dialog.rs#L1-L40)
- [popover.rs:1-30](file://rust/crates/front-ui/src/components/popover.rs#L1-L30)
- [menu.rs:1-25](file://rust/crates/front-ui/src/components/menu.rs#L1-L25)
- [tooltip.rs:1-16](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L16)
- [record_index.rs:26-30](file://rust/crates/front-app/src/record_index.rs#L26-L30)

## Core Components
The following table summarizes each component’s purpose, placement model, portal behavior, and accessibility contract.

| Component | Purpose | Placement / Positioning | Portal Mounting | Key ARIA | Keyboard Behavior | Programmatic Control |
|---|---|---|---|---|---|---|
| `Modal` | Block-level dialog for confirmations, critical workflows, or secondary pages. | Centers its popup within a viewport container; uses a dedicated modal width token. | Portal-mounted content rendered above other UI. | Popup has `role="dialog"` plus `aria-labelledby`; backdrop and viewport have `role="presentation"`. Supports optional `aria-describedby`. | `Escape` closes when it is the top overlay. Focus is trapped inside the popup. | Controlled via `open` signal or uncontrolled via `default_open`; state changes go through `on_open_change`. |
| `Popover` | Floating contextual help or actions anchored to a trigger element. | Fixed positioning relative to the trigger; side flips and alignment adjustments. | Trigger stays in document tree; content is portal-mounted. | Trigger has `aria-haspopup="dialog"`, `aria-expanded`, and `aria-controls`. Content has `role="dialog"` plus `aria-labelledby`. | `Escape` closes when the popover is the top overlay. Click outside or loss of focus can close it. | Controlled via `open` or uncontrolled via `default_open`; configurable `placement`. |
| `Menu` | Action menu attached to an owner (often a button). Renders semantic items. | Exposes `MenuPlacement`, commonly placed below its owner. | Root element may be hidden until open; item elements are buttons with `tabindex` updates. | Root has `role="menu"`. Items use `role="menuitem"` or `role="menuitemradio"` depending on selection mode. | Arrow keys navigate among items. Home/End jump to first/last enabled item. Typeahead selects items by prefix. Escape or Shift+Tab dismisses. | Controlled via `open`; initial focused item selected from `selected` item or first enabled item. |
| `Tooltip` | Lightweight floating hint without activation logic. | Uses CSS-side tokens (`Top`, `Right`, `Bottom`, `Left`) and positioner classes. | Pure presentational markup; no portal or overlay state. | Popup has `role="tooltip"` and data-open marker when visible. No interactive trapping. | No keyboard activation handled by the component itself. Displayed by consuming code using `open`. | Rendered conditionally by consuming application state through the `open` prop. |

**Section sources**
- [dialog.rs:17-40](file://rust/crates/front-ui/src/components/dialog.rs#L17-L40)
- [dialog.rs:60-130](file://rust/crates/front-ui/src/components/dialog.rs#L60-L130)
- [dialog.rs:240-350](file://rust/crates/front-ui/src/components/dialog.rs#L240-L350)
- [popover.rs:15-85](file://rust/crates/front-ui/src/components/popover.rs#L15-L85)
- [popover.rs:180-280](file://rust/crates/front-ui/src/components/popover.rs#L180-L280)
- [popover.rs:360-605](file://rust/crates/front-ui/src/components/popover.rs#L360-L605)
- [menu.rs:7-20](file://rust/crates/front-ui/src/components/menu.rs#L7-L20)
- [menu.rs:55-120](file://rust/crates/front-ui/src/components/menu.rs#L55-L120)
- [menu.rs:210-330](file://rust/crates/front-ui/src/components/menu.rs#L210-L330)
- [menu.rs:360-520](file://rust/crates/front-ui/src/components/menu.rs#L360-L520)
- [tooltip.rs:5-14](file://rust/crates/front-ui/src/components/tooltip.rs#L5-L14)
- [tooltip.rs:18-82](file://rust/crates/front-ui/src/components/tooltip.rs#L18-L82)

## Architecture Overview
All floating overlays share a coordinated lifecycle implemented in `OverlaySupport`:

1. **Portal rendering:** The `overlay_portal` helper renders child content through Leptos’ portal so overlays appear at the document root rather than inside scoped layout trees.
2. **Overlay stack:** Each opening overlay pushes a numeric ID onto a process-scoped stack. The most recent ID is considered the “top” overlay.
3. **Global event bus:** A custom window event notifies subscribers whenever an overlay is pushed or removed. Components subscribe only to whether their own ID remains on top.
4. **Scroll lock:** When a modal opens, body scroll is locked. Multiple concurrent locks are counted so the last release restores original styles.
5. **Background inertness:** Before showing a modal, sibling nodes outside the active modal are marked inert and given `aria-hidden="true"`, preserving user-agent modal semantics while avoiding `aria-modal`.
6. **Focus utilities:** Helpers discover visible, non-disabled focusable descendants and allow tab-loop traversal around a container.

```mermaid
sequenceDiagram
    participant App as "Consumer Component"
    participant Overlay as "OverlaySupport Stack"
    participant Modal as "Modal"
    participant Popover as "Popover"
    participant Menu as "Menu"

    App->>Modal: open = true
    Modal->>Overlay: push_overlay(id)
    Overlay-->>Modal: overlay_top_signal(true)
    Modal->>Modal: acquire_scroll_lock()
    Modal->>Modal: hide_modal_background(popup)
    Modal->>Modal: focus_first(popup)

    App->>Popover: open = true
    Popover->>Overlay: push_overlay(id)
    Overlay-->>Popover: overlay_top_signal(true)
    Popover->>Popover: position_popover(trigger, content)
    Popover->>Popover: focus_first(content)

    Note over Modal,Popover: If another overlay opens, previous overlays detect is_top_overlay=false and stop handling top-layer interactions.

    Modal->>Overlay: remove_overlay(id)
    Popover->>Overlay: remove_overlay(id)
    Overlay-->>App: global overlay-changed events
```

**Diagram sources**
- [overlay_support.rs:184-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L184-L260)
- [overlay_support.rs:262-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L262-L354)
- [dialog.rs:90-180](file://rust/crates/front-ui/src/components/dialog.rs#L90-L180)
- [dialog.rs:200-250](file://rust/crates/front-ui/src/components/dialog.rs#L200-L250)
- [popover.rs:210-330](file://rust/crates/front-ui/src/components/popover.rs#L210-L330)

**Section sources**
- [overlay_support.rs:22-34](file://rust/crates/front-ui/src/components/overlay_support.rs#L22-L34)
- [overlay_support.rs:38-55](file://rust/crates/front-ui/src/components/overlay_support.rs#L38-L55)
- [overlay_support.rs:163-182](file://rust/crates/front-ui/src/components/overlay_support.rs#L163-L182)
- [overlay_support.rs:204-236](file://rust/crates/front-ui/src/components/overlay_support.rs#L204-L236)
- [overlay_support.rs:262-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L262-L354)

## Detailed Component Analysis

### Shared Overlay Support
`OverlaySupport` is the foundational subsystem that manages overlay identity, visibility coordination, focus traps, editable-target detection, and scroll locks.

Key responsibilities:
- **Unique overlay IDs:** Generated sequentially for each overlay instance.
- **Stack push/remove/top check:** Tracks active overlays and tells subscribers whether their overlay owns the foreground.
- **Modal background hiding:** Temporarily sets siblings outside the active modal to inert and hidden from assistive technologies, then restores them.
- **Scroll lock count:** Prevents unintended body scrolling while modals are active.
- **Focus traversal:** Computes focusable nodes based on selectors, visibility, inert ancestors, disabled forms, and explicit negative tab indices.

```mermaid
flowchart TD
    Start(["Overlay opened"]) --> AssignId["Assign next overlay id"]
    AssignId --> PushStack["Push id onto OVERLAY_STACK"]
    PushStack --> DispatchEvent["Dispatch nudge:overlay-changed"]
    DispatchEvent --> SubscribeCheck{"Subscribed overlay is top?"}
    SubscribeCheck -->|"No"| Exit["Skip top-layer effects"]
    SubscribeCheck -->|"Yes"| EnableEffects["Enable focus trap, scroll lock, background hiding"]
    EnableEffects --> WaitForClose["Listen for escape, click outside, or programmatic close"]
    WaitForClose --> RemoveFromStack["Remove id from stack"]
    RemoveFromStack --> RestoreBackground["Restore aria-hidden and inert on siblings"]
    RestoreBackground --> MaybeUnlockScroll{"Scroll lock count == 0?"}
    MaybeUnlockScroll -->|"Yes"| RestoreStyles["Restore body overflow"]
    MaybeUnlockScroll -->|"No"| KeepLocked["Keep existing scroll style"]
    RestoreStyles --> End(["Overlay deactivated"])
    KeepLocked --> End
```

**Diagram sources**
- [overlay_support.rs:204-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L204-L260)
- [overlay_support.rs:296-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L296-L354)

#### Focus Trapping Algorithm
When Tab is pressed inside a modal, `trap_focus` computes all eligible focusable elements and wraps focus between the first and last. It accounts for:
- Visible elements.
- Absence of `hidden`, `inert`, or ancestor `[inert]`.
- Disabled form controls.
- Explicit negative `tabindex`.
- Elements with `display: none` or `visibility: hidden | collapse`.
- Autofocus preference, otherwise the first focusable node receives focus.

```mermaid
flowchart TD
    KeyDown["Keyboard Tab event inside container"] --> CheckVisible["Compute focusable elements"]
    CheckVisible --> Empty{"Any focusable?"}
    Empty -->|"No"| TrapSelf["Prevent default and refocus container"]
    Empty -->|"Yes"| FindEdges["Find first and last focusable"]
    FindEdges --> ActiveEl["Read current active element"]
    ActiveEl --> Direction{"Shift+Tab forward or backward?"}
    Direction -->|"Backward from first or not inside"| BackWrap["Move focus to last focusable"]
    Direction -->|"Forward from last or not inside"| ForwardWrap["Move focus to first focusable"]
    BackWrap --> Done(["Focus wrapped"])
    ForwardWrap --> Done
    TrapSelf --> Done
```

**Diagram sources**
- [overlay_support.rs:118-182](file://rust/crates/front-ui/src/components/overlay_support.rs#L118-L182)

**Section sources**
- [overlay_support.rs:38-55](file://rust/crates/front-ui/src/components/overlay_support.rs#L38-L55)
- [overlay_support.rs:118-182](file://rust/crates/front-ui/src/components/overlay_support.rs#L118-L182)
- [overlay_support.rs:204-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L204-L260)
- [overlay_support.rs:262-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L262-L354)

### Dialog Component (`Modal`)
`Modal` implements a fullscreen modal dialog backed by portal rendering, focus trapping, scroll locking, and a presentation-style backdrop.

Important behaviors:
- Controlled/uncontrolled `open` support with `on_open_change`.
- Internal mount delay ensures animations and transitions receive correct `data-state`.
- On open, it captures the previously focused element, adds itself to the overlay stack, locks scroll, hides backgrounds, then focuses the popup after animation frames.
- On close, it removes the overlay, releases scroll locks, restores background inertness, restores focus, and delays final unmount.
- `Escape` only closes if this modal is the top overlay.

Accessibility output validated by tests:
- Popup role `dialog`.
- Title link via `aria-labelledby`.
- Optional description via `aria-describedby`.
- Backdrop and viewport as presentational containers.

Size handling:
- `ModalSize` enum maps to human-readable size strings and CSS variables controlling `inline-size`.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Modal as "Modal"
    participant Overlay as "OverlaySupport"
    participant DOM as "Document Body"

    User->>Modal: set open = true
    Modal->>Modal: capture previous focus
    Modal->>Overlay: push_overlay(overlay_id)
    Modal->>DOM: acquire_scroll_lock()
    DOM->>Modal: scroll locked
    Modal->>Overlay: hide_modal_background(overlay_id, popup)
    Overlay->>DOM: mark siblings inert + aria-hidden
    Modal->>Modal: request_animation_frame focus_first(popup)
    User->>Modal: press Escape
    Modal->>Modal: check is_top_overlay()
    alt Top overlay
        Modal->>Modal: request_close()
        Modal->>Overlay: remove_overlay()
        Modal->>DOM: release_scroll_lock()
        Modal->>Overlay: restore_modal_background()
        Modal->>Modal: restore_focus(previous)
    else Not top overlay
        Modal->>Modal: ignore key
    end
```

**Diagram sources**
- [dialog.rs:90-130](file://rust/crates/front-ui/src/components/dialog.rs#L90-L130)
- [dialog.rs:130-190](file://rust/crates/front-ui/src/components/dialog.rs#L130-L190)
- [dialog.rs:200-350](file://rust/crates/front-ui/src/components/dialog.rs#L200-L350)
- [overlay_support.rs:296-354](file://rust/crates/front-ui/src/components/overlay_support.rs#L296-L354)

#### Leptos Usage Example Pattern: Modal Dialog
A typical controlled modal stores `open` state in the page component and passes the signal into `Modal`.

```mermaid
sequenceDiagram
    participant Page as "Record Index Page"
    participant Signal as "Leptos Signal open_create"
    participant Modal as "Modal"

    Page->>Signal: show_create.set(true)
    Signal->>Modal: open = true
    Modal->>Page: on_open_change(false)
    Page->>Signal: show_create.set(false)
```

Practical integration in this repository can be found where record creation is triggered from the record index page.

**Section sources**
- [dialog.rs:28-58](file://rust/crates/front-ui/src/components/dialog.rs#L28-L58)
- [dialog.rs:60-130](file://rust/crates/front-ui/src/components/dialog.rs#L60-L130)
- [dialog.rs:200-350](file://rust/crates/front-ui/src/components/dialog.rs#L200-L350)
- [dialog.rs:352-386](file://rust/crates/front-ui/src/components/dialog.rs#L352-L386)
- [record_index.rs:1200-1220](file://rust/crates/front-app/src/record_index.rs#L1200-L1220)

### Popover Component
`Popover` provides a fixed-position floating panel anchored to a trigger. Its core positioning logic measures both the trigger and the content and chooses a direction that fits the viewport.

Positioning algorithm highlights:
- Starts with the requested side and alignment.
- Checks fit against viewport height or width.
- Flips sides when needed: top becomes bottom, left becomes right, and vice versa.
- Calculates `left`/`top` positions and clamps them within padding.
- Applies fixed `position: fixed`, reads computed dimensions, then writes `data-side` and `data-align`.

Interaction model:
- Clicking the trigger toggles open state.
- Closing occurs on `Escape`, clicking outside the root/content, losing focus out of root/content, resize, or scroll.
- First focusable element inside content is focused when open completes.
- Overlay-aware: ignores input unless it is the top overlay.

ARIA contract:
- Trigger: `type="button"`, `aria-haspopup="dialog"`, `aria-expanded`, `aria-controls`.
- Content: `role="dialog"`, `aria-labelledby` pointing to the trigger, `tabindex="-1"`.

```mermaid
flowchart TD
    Open["Trigger clicked"] --> Measure["Measure trigger rect and content rect"]
    Measure --> FitCheck{"Does preferred side fit?"}
    FitCheck -->|"No"| Flip["Flip side: top↔bottom, left↔right"]
    FitCheck -->|"Yes"| Calculate["Calculate left/top based on alignment"]
    Flip --> Calculate
    Calculate --> Clamp["Clamp position to viewport padding"]
    Clamp --> ApplyStyle["Apply fixed inset values"]
    ApplyStyle --> Animate["Set entered state and reposition once more"]
    Animate --> FocusContent["Focus first focusable element"]
```

**Diagram sources**
- [popover.rs:24-180](file://rust/crates/front-ui/src/components/popover.rs#L24-L180)
- [popover.rs:210-330](file://rust/crates/front-ui/src/components/popover.rs#L210-L330)

#### Leptos Usage Example Pattern: Contextual Help
A contextual help popover binds a toggle signal to `open` and supplies an `on_open_change` callback for two-way control. The trigger can be any view and the content renders arbitrary panels.

```mermaid
sequenceDiagram
    participant UI as "UI Button"
    participant State as "bool open signal"
    participant Popover as "Popover"

    UI->>State: set(open.toggle())
    State->>Popover: open = bool
    alt Click outside or Escape
        Popover->>State: set(false)
    end
```

There are no direct `Popover` usage examples in the currently indexed application files; however, the component API supports controlled signals, placement options, and arbitrary triggers/content slots.

**Section sources**
- [popover.rs:24-180](file://rust/crates/front-ui/src/components/popover.rs#L24-L180)
- [popover.rs:180-280](file://rust/crates/front-ui/src/components/popover.rs#L180-L280)
- [popover.rs:280-605](file://rust/crates/front-ui/src/components/popover.rs#L280-L605)
- [popover.rs:540-615](file://rust/crates/front-ui/src/components/popover.rs#L540-L615)

### Menu Component
`Menu` is a semantic action menu. It does not manage absolute positioning internally but exposes placement metadata and keyboard interaction conventions that consumers typically pair with a popover-style overlay.

Key behaviors:
- Renders root `role="menu"` with header, group labels, item list, and a separator.
- Item roles switch between `menuitem` and `menuitemradio` when any item is selected.
- Maintains `focused_index` and updates `tabindex` to route arrow navigation only to the highlighted item.
- Wraps navigation over disabled items.
- Supports typeahead: typing one or several characters finds the next matching item within 500 milliseconds.
- Closes on `Escape`, Shift+Tab leaving the menu, clicking or focusing outside.
- Focus is restored to the trigger or previous focus target if appropriate.

```mermaid
classDiagram
    class Menu {
        +Vec~MenuItemDef~ items
        +Signal~bool~ open
        +bool default_open
        +NodeRef~Button~ trigger_ref
        +MenuPlacement placement
        +string group_label
        +any header
        +string class
        +string aria_label
        +Callback~string~ on_select
        +Callback~()~ on_close
    }

    class MenuItemDef {
        +string label
        +bool selected
        +bool disabled
        +string accent
        +string icon
        +new(label)
        +selected(label)
    }

    class MenuPlacement {
        +as_str() string
    }

    Menu --> MenuItemDef : "renders many"
    Menu --> MenuPlacement : "uses"
```

**Diagram sources**
- [menu.rs:32-60](file://rust/crates/front-ui/src/components/menu.rs#L32-L60)
- [menu.rs:55-95](file://rust/crates/front-ui/src/components/menu.rs#L55-L95)
- [menu.rs:100-170](file://rust/crates/front-ui/src/components/menu.rs#L100-L170)

#### Leptos Usage Example Pattern: Dropdown Menu
Use a state signal for `open`, pass menu items with optional selection state, and handle selection with `on_select`. Combine with a trigger that opens or toggles the menu.

```mermaid
sequenceDiagram
    participant User as "User"
    participant View as "Dropdown Trigger"
    participant State as "show_views"
    participant Menu as "Menu"

    View->>State: toggle show_views
    State->>Menu: open = show_views
    User->>Menu: ArrowDown
    Menu->>Menu: compute next_enabled_index()
    Menu->>View: update highlighted and focused item
    User->>Menu: Enter or click
    Menu->>View: on_select(selected_label)
```

**Section sources**
- [menu.rs:32-60](file://rust/crates/front-ui/src/components/menu.rs#L32-L60)
- [menu.rs:100-170](file://rust/crates/front-ui/src/components/menu.rs#L100-L170)
- [menu.rs:210-330](file://rust/crates/front-ui/src/components/menu.rs#L210-L330)
- [menu.rs:360-520](file://rust/crates/front-ui/src/components/menu.rs#L360-L520)
- [record_index.rs:1100-1115](file://rust/crates/front-app/src/record_index.rs#L1100-L1115)

### Tooltip Component
`Tooltip` is a lightweight, presentational component. It does not implement overlay stacking, focus trapping, or dynamic placement. Instead, consuming code decides whether the tooltip should render.

Properties include:
- `content`: primary fallback text displayed when no title or description is provided.
- `title`: headline-like content.
- `description`: additional explanation.
- `icon`: optional leading icon node.
- `side`: visual placement side.
- `open`: marks content as visible through `data-open`.
- Semantic structure includes a positioner wrapper, a popup div with `role="tooltip"`, optional arrow, and semantic inner spans.

Because it contains no user interaction logic, accessibility guidance applies at the call site: ensure the associated trigger controls visibility and that tooltips do not become interactive themselves.

```mermaid
flowchart TD
    Props["Tooltip props received"] --> DetermineSide["Determine side and classes"]
    DetermineSide --> ShowContent{"Has title or description?"}
    ShowContent -->|"Yes"| Slots["Render title and description slots"]
    ShowContent -->|"No"| Fallback["Fallback to content"]
    Slots --> MarkOpen["Mark data-open when open=true"]
    Fallback --> MarkOpen
    MarkOpen --> Render["Render positioner + popup + arrow"]
```

**Diagram sources**
- [tooltip.rs:18-82](file://rust/crates/front-ui/src/components/tooltip.rs#L18-L82)

**Section sources**
- [tooltip.rs:1-82](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L82)
- [tooltip.rs:84-126](file://rust/crates/front-ui/src/components/tooltip.rs#L84-L126)

## Dependency Analysis
The following diagram shows how the overlay components depend on shared infrastructure and the app.

```mermaid
graph TB
    O["overlay_support.rs"]
    D["dialog.rs"]
    P["popover.rs"]
    M["menu.rs"]
    T["tooltip.rs"]
    R["record_index.rs"]

    D --> O
    P --> O
    M --> O
    T -->|none from overlay_support| D
    R --> D
    R --> M
```

Observed dependency characteristics:
- All interactive overlays except `Tooltip` rely on `OverlaySupport` for portal mounting, overlay stack coordination, and focus helpers.
- `Tooltip` is presentational and depends only on shared class and theme utilities.
- Application code consumes `Modal` and `Menu` directly and may compose them together with state-driven rendering.

**Diagram sources**
- [dialog.rs:1-40](file://rust/crates/front-ui/src/components/dialog.rs#L1-L40)
- [popover.rs:1-25](file://rust/crates/front-ui/src/components/popover.rs#L1-L25)
- [menu.rs:1-18](file://rust/crates/front-ui/src/components/menu.rs#L1-L18)
- [record_index.rs:26-30](file://rust/crates/front-app/src/record_index.rs#L26-L30)

**Section sources**
- [dialog.rs:1-40](file://rust/crates/front-ui/src/components/dialog.rs#L1-L40)
- [popover.rs:1-25](file://rust/crates/front-ui/src/components/popover.rs#L1-L25)
- [menu.rs:1-18](file://rust/crates/front-ui/src/components/menu.rs#L1-L18)
- [tooltip.rs:1-16](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L16)
- [record_index.rs:26-30](file://rust/crates/front-app/src/record_index.rs#L26-L30)

## Performance Considerations
- **Portal cost:** Every open overlay mounts through the portal mechanism. Repeated open/close cycles briefly create and remove portal roots. Components already delay final unmount using short timeouts to let CSS transitions finish.
- **Position recalculation:** Popover recalculates on resize, scroll, and first open frame. Avoid animating large ancestor layouts frequently when popovers are open.
- **Focus queries:** Computing focusable elements performs DOM queries and style checks. This is only triggered when focus moves or dialogs open; avoid putting extremely deep, dynamically changing subtrees behind focus traps.
- **Scroll lock counter:** Scroll style changes happen once per matching acquire/release pair. Nested modals should always balance `acquire_scroll_lock()` and `release_scroll_lock()` calls; the counter protects against premature restoration.
- **Typeahead timing:** Menu typeahead resets after 500 milliseconds, which balances usability with memory and timer overhead.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Escape Key Does Not Close an Overlay
Likely causes:
- Another overlay has higher priority in the overlay stack. Only the top overlay handles `Escape`.
- The event handler returns early because `is_top_overlay(id)` returns false.
- For menus, `Escape` explicitly closes the menu even when it is not part of the overlay stack.

What to inspect:
- Whether the overlay received an ID from `next_overlay_id`.
- Whether `push_overlay` runs before UI effects begin.
- For `Modal`, verify `is_top_overlay(overlay_id)` guards around the keydown handler.

**Section sources**
- [dialog.rs:200-250](file://rust/crates/front-ui/src/components/dialog.rs#L200-L250)
- [popover.rs:470-520](file://rust/crates/front-ui/src/components/popover.rs#L470-L520)
- [menu.rs:410-520](file://rust/crates/front-ui/src/components/menu.rs#L410-L520)
- [overlay_support.rs:220-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L220-L260)

### Focus Moves Outside the Dialog
Likely causes:
- The first focusable descendant was hidden or disabled.
- `autofocus` points to an unrelated element.
- Container content changed during an animation phase before `entered` became true.
- Parent nodes are inert, making descendants unreachable.

What to inspect:
- Verify that the popup element is connected, not inert, and has visible focusable children.
- Confirm that focus trapping only runs when the modal is the top overlay.
- Check whether background hiding temporarily adds inert to unrelated parts of the DOM.

**Section sources**
- [overlay_support.rs:56-118](file://rust/crates/front-ui/src/components/overlay_support.rs#L56-L118)
- [overlay_support.rs:118-182](file://rust/crates/front-ui/src/components/overlay_support.rs#L118-L182)
- [dialog.rs:130-190](file://rust/crates/front-ui/src/components/dialog.rs#L130-L190)
- [overlay_support.rs:262-318](file://rust/crates/front-ui/src/components/overlay_support.rs#L262-L318)

### Popover Overflows the Viewport or Stays Behind Another Overlay
Likely causes:
- The requested side does not fit, but flipping logic did not apply due to unexpected computed sizes.
- Resize or scroll listeners were not registered or cleaned up.
- Another overlay opened later, causing `is_top_overlay` to return false.

What to inspect:
- Inspect `data-side`, `data-align`, and the computed `left`/`top` values on the popover content.
- Verify resize and scroll listeners attach/detach with the popover’s lifecycle.
- Check overlay stack order if multiple floating panels are used.

**Section sources**
- [popover.rs:24-180](file://rust/crates/front-ui/src/components/popover.rs#L24-L180)
- [popover.rs:300-460](file://rust/crates/front-ui/src/components/popover.rs#L300-L460)
- [overlay_support.rs:204-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L204-L260)

### Click Outside Does Not Close a Menu
Likely causes:
- The consumer still owns open state and overrides `request_close`.
- The click target falls inside either the menu root or the trigger.
- Event listener attachment occurred after the click.

What to inspect:
- Ensure the menu registers a document-level click handler on open and removes it on cleanup.
- Check whether `trigger_ref` exists for click containment.
- Validate the consuming component’s open-closing logic.

**Section sources**
- [menu.rs:210-310](file://rust/crates/front-ui/src/components/menu.rs#L210-L310)
- [menu.rs:520-563](file://rust/crates/front-ui/src/components/menu.rs#L520-L563)

### Background Remains Inert After Closing a Modal
Likely causes:
- The closing path did not call `restore_modal_background(overlay_id)`.
- Multiple nested overlays share the same stored modal background entry incorrectly.
- An earlier error prevented cleanup.

What to inspect:
- Confirm the modal removes its overlay ID before releasing scroll locks.
- Validate that every open path pushes an overlay ID and every close path removes it.
- Check that `hide_modal_background` records sibling state keyed by that overlay’s ID.

**Section sources**
- [dialog.rs:90-130](file://rust/crates/front-ui/src/components/dialog.rs#L90-L130)
- [dialog.rs:200-250](file://rust/crates/front-ui/src/components/dialog.rs#L200-L250)
- [overlay_support.rs:236-296](file://rust/crates/front-ui/src/components/overlay_support.rs#L236-L296)

## Accessibility Reference
The components implement practical accessibility rules suitable for keyboard and screen reader users. They are not perfect replacements for native HTML `<dialog>`, but they emulate important modal behaviors.

| Concern | Implementation | Recommendation |
|---|---|---|
| Modal focus management | Captures previously focused element, focuses the first focusable popup element on enter, traps Tab inside the dialog, and restores focus on close. | Ensure the first focusable element inside your modal makes sense for the workflow. |
| Escape key | Modal and popover close only while they are the top overlay. Menu closes explicitly on Escape. | Do not add conflicting Escape handlers below these layers. |
| Click-outside dismissal | Popover and Menu listen for clicks outside their root or content and close. Modal closes on backdrop click. | Keep the clickable trigger and content inside the documented root boundaries. |
| Scroll locking | Body scroll is locked while a modal is open, using a reference counter. | Always keep paired open/close paths balanced. |
| Screen reader isolation | Siblings outside the active modal are marked inert and given `aria-hidden="true"`. | Avoid placing essential information in those siblings while a modal is open. |
| Roles | Modal popup has `role="dialog"`; backdrop and viewport containers have `role="presentation"`. Popover content also uses `role="dialog"`. Menu uses `role="menu"` and item roles use `menuitem` or `menuitemradio`. Tooltip uses `role="tooltip"`. | Treat these roles as contracts for assistive technology behavior. |
| Label relationships | Modal uses `aria-labelledby` plus optional `aria-describedby`. Popover trigger exposes `aria-haspopup`, `aria-expanded`, and `aria-controls`. | Keep generated IDs stable and meaningful across rerenders. |
| Editable content | Overlays avoid interfering with editable targets using `is_editable_target`. | Keep inputs and text editors usable inside overlays; menu disables typeahead when the target is editable. |

**Section sources**
- [dialog.rs:240-350](file://rust/crates/front-ui/src/components/dialog.rs#L240-L350)
- [popover.rs:520-605](file://rust/crates/front-ui/src/components/popover.rs#L520-L605)
- [menu.rs:360-520](file://rust/crates/front-ui/src/components/menu.rs#L360-L520)
- [tooltip.rs:18-82](file://rust/crates/front-ui/src/components/tooltip.rs#L18-L82)
- [overlay_support.rs:182-260](file://rust/crates/front-ui/src/components/overlay_support.rs#L182-L260)

## Conclusion
The overlay and navigation layer centers around a consistent overlay lifecycle managed by `OverlaySupport`. `Modal` implements a focused, accessible, full-screen modal with focus trapping and background isolation. `Popover` anchors floating content with robust viewport-safe positioning. `Menu` provides a fully keyboard-navigable, semantically rich action menu. `Tooltip` is a simple presentational tooltip whose display is owned by the caller.

For best results:
- Prefer controlled state signals for predictable behavior.
- Let the overlay stack decide top-layer responsibility; do not manually suppress `Escape` for other overlays.
- Put meaningful, focusable content in the first focusable position.
- Maintain stable ARIA relationships between triggers and content.
- Use `Modal` for truly modal experiences, `Popover` for contextual floating content, `Menu` for navigable actions, and `Tooltip` for lightweight hints.

[No sources needed since this section summarizes without analyzing specific files]