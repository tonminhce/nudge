# UI Component Reference

<cite>
**Referenced Files in This Document**
- [components.rs](file://rust/crates/front-ui/src/components.rs)
- [lib.rs](file://rust/crates/front-ui/src/lib.rs)
- [button.rs](file://rust/crates/front-ui/src/components/button.rs)
- [input.rs](file://rust/crates/front-ui/src/components/input.rs)
- [select.rs](file://rust/crates/front-ui/src/components/select.rs)
- [dialog.rs](file://rust/crates/front-ui/src/components/dialog.rs)
- [table.rs](file://rust/crates/front-ui/src/components/table.rs)
- [tabs.rs](file://rust/crates/front-ui/src/components/tabs.rs)
- [badge.rs](file://rust/crates/front-ui/src/components/badge.rs)
- [avatar.rs](file://rust/crates/front-ui/src/components/avatar.rs)
- [animations.css](file://rust/crates/front-app/assets/animations.css)
- [checkbox.rs](file://rust/crates/front-ui/src/components/checkbox.rs)
- [chip.rs](file://rust/crates/front-ui/src/components/chip.rs)
- [breadcrumb.rs](file://rust/crates/front-ui/src/components/breadcrumb.rs)
- [collapsible.rs](file://rust/crates/front-ui/src/components/collapsible.rs)
- [menu.rs](file://rust/crates/front-ui/src/components/menu.rs)
- [popover.rs](file://rust/crates/front-ui/src/components/popover.rs)
- [switch.rs](file://rust/crates/front-ui/src/components/switch.rs)
- [tag.rs](file://rust/crates/front-ui/src/components/tag.rs)
- [textarea.rs](file://rust/crates/front-ui/src/components/textarea.rs)
- [toast.rs](file://rust/crates/front-ui/src/components/toast.rs)
- [tooltip.rs](file://rust/crates/front-ui/src/components/tooltip.rs)
- [icon_button.rs](file://rust/crates/front-ui/src/components/icon_button.rs)
- [list_item.rs](file://rust/crates/front-ui/src/components/list_item.rs)
- [separator.rs](file://rust/crates/front-ui/src/components/separator.rs)
- [side_panel.rs](file://rust/crates/front-ui/src/components/side_panel.rs)
- [citations.rs](file://rust/crates/front-ui/src/components/citations.rs)
- [overlay_support.rs](file://rust/crates/front-ui/src/components/overlay_support.rs)
- [skeleton.rs](file://rust/crates/front-ui/src/components/skeleton.rs)
- [test-animation-browser.mjs](file://rust/tools/test-animation-browser.mjs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Animation Transitions and Motion Parity](#animation-transitions-and-motion-parity)
4. [Core Components](#core-components)
5. [Architecture Overview](#architecture-overview)
6. [Detailed Component Analysis](#detailed-component-analysis)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document is an API reference for the Leptos UI components published through the `front-ui` crate. It covers every requested component, documenting props, events, slots, styles, accessibility attributes, composition patterns, validation behavior, lifecycle concerns, keyboard and screen-reader behavior, responsive considerations, and shared motion semantics.

All examples use idiomatic Leptos syntax without embedding complete Rust program sources. For actual file locations of definitions referenced here, follow the provided source links.

**Section sources**
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Project Structure
The UI library is organized under `rust/crates/front-ui/src/components`, with one module per component. The public surface re-exports each component through `components.rs`. Shared helpers such as class concatenation are centralized under `button::join_classes`, and DOM IDs are generated via `next_dom_id`. Theme tokens and color utilities live separately under `tokens` and `theme`.

```mermaid
graph TB
    FrontUI["front-ui crate"]
    Components["components module"]
    Button["button"]
    Input["input"]
    Select["select"]
    Dialog["dialog"]
    Table["table"]
    Tabs["tabs"]
    Badge["badge"]
    Avatar["avatar"]
    Checkbox["checkbox"]
    Chip["chip"]
    Breadcrumb["breadcrumb"]
    Collapsible["collapsible"]
    Menu["menu"]
    Popover["popover"]
    Switch["switch"]
    Tag["tag"]
    Textarea["textarea"]
    Toast["toast"]
    Tooltip["tooltip"]
    IconButton["icon_button"]
    ListItem["list_item"]
    Separator["separator"]
    SidePanel["side_panel"]
    Skeleton["skeleton"]
    Citations["citations"]

    FrontUI --> Components
    Components --> Button
    Components --> Input
    Components --> Select
    Components --> Dialog
    Components --> Table
    Components --> Tabs
    Components --> Badge
    Components --> Avatar
    Components --> Checkbox
    Components --> Chip
    Components --> Breadcrumb
    Components --> Collapsible
    Components --> Menu
    Components --> Popover
    Components --> Switch
    Components --> Tag
    Components --> Textarea
    Components --> Toast
    Components --> Tooltip
    Components --> IconButton
    Components --> ListItem
    Components --> Separator
    Components --> SidePanel
    Components --> Skeleton
    Components --> Citations
```

**Diagram sources**
- [components.rs:3-56](file://rust/crates/front-ui/src/components.rs#L3-L56)

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Animation Transitions and Motion Parity
Twenty 2.61 animation parity is realized through generated keyframes and motion classes under `@layer twenty-ui-motion` in `rust/crates/front-app/assets/animations.css`. Most component transitions rely on CSS custom property durations instead of hard-coded timings:

| Token | Typical Meaning | Notable Behaviors |
|---|---|---|
| `--t-animation-duration-instant` | Immediate or near-immediate state change | Button root background, popover action roots, some fast visibility transitions. |
| `--t-animation-duration-fast` | Approximately 75 ms when multiplied by the generated layer multiplier | Popover open/close, tooltip open/close, toast movement, command menu slide-in, avatar pulsing. |
| `--t-animation-duration-normal` | Approximately 150–300 ms depending on generator configuration | Controls and switch thumb transitions, collapsible dimensions, record row updates. |
| `--t-animation-duration-slow` | Long transitions | Progress ring spin, certain loading rotations. |

### Keyframe Inventory
The animations stylesheet defines keyframes used across components, including but not limited to:

| Keyframe | Usage | Behavior |
|---|---|---|
| `_skeletonShimmer_17v1i_1` | Skeleton shimmer element | Translates from `translateX(-100%)` to `translateX(100%)` over 1.5 s ease-in-out infinite. |
| `_avatarPulsing_1bbob_1` | Pulsing avatar | Alternates opacity between full and reduced to indicate activity. |
| `_toastCountdown_1vuo8_1` | Toast countdown bar | Animates width from its CSS variable width down to zero linearly. |
| `_progressRingIndeterminate_14fj6_1` | Indeterminate progress ring | Rotates by 270°. |
| `_progressBarIndeterminate_16agp_1` | Indeterminate progress bar | Moves from `-100%` to `400%`. |
| `fadein`, `fadeOut`, `progress`, `spin`, `rotation`, `shimmer-wave-*` | Legacy, shared, and upstream compatibility animations | Reused where components inherit styling contracts. |

### Overlay Portal Lifecycles
Popover, tooltip, select, dialog, menu, and collapsible overlays use `overlay_portal` to mount their floating content into the DOM portal tree. On the WebAssembly target, this separates portal children from application view hierarchy; tests verify that the positioned popup is attached under `document.body`, is outside `.gallery`, has fixed positioning, and receives a very high z-index.

For every animated overlay, two lifecycle attributes coordinate opening and closing:

| Attribute | Value Logic | Effect |
|---|---|---|
| `data-starting-style` | Set during first open after mount | Tells the motion layer to start entrance animation; exit classes override the transition to immediate state. |
| `data-ending-style` | Set during close after mount | Tells the motion layer to run exit animation and then hide the portal. |
| `inert` | Empty attribute when closed/exiting | Prevents assistive technology from treating invisible or exiting content as interactable. |

```mermaid
sequenceDiagram
    User as User Interaction
    Trigger as Trigger Element
    Portal as overlay_portal
    Positioner as position_popover
    Style as CSS Transition Layer

    User->>Trigger: Click / hover / open
    Trigger->>Portal: Mount floating children
    Portal->>Positioner: Compute placement and bounds
    Positioner->>Portal: Return fixed coordinates and data-side/data-align
    Portal->>Style: Render with data-starting-style
    Style->>Portal: Entrance animation completes
    Portal->>Style: Remove data-starting-style
    Note over Portal,Style: Data-ending-style is set when closing
    Style->>Portal: Exit animation hides portal
    Portal->>Portal: Apply inert while hidden
```

**Diagram sources**
- [dialog.rs:241-282](file://rust/crates/front-ui/src/components/dialog.rs#L241-L282)
- [popover.rs:477-511](file://rust/crates/front-ui/src/components/popover.rs#L477-L511)
- [tooltip.rs:194-214](file://rust/crates/front-ui/src/components/tooltip.rs#L194-L214)
- [select.rs:223-243](file://rust/crates/front-ui/src/components/select.rs#L223-L243)
- [animations.css:1-566](file://rust/crates/front-app/assets/animations.css#L1-L566)
- [test-animation-browser.mjs:153-183](file://rust/tools/test-animation-browser.mjs#L153-L183)
- [test-animation-browser.mjs:225-265](file://rust/tools/test-animation-browser.mjs#L225-L265)

### Dialog Backdrop Ordering
Dialog viewport applies theme class and scheme style, while its backing backdrop is rendered before the viewport so the dialog popup visually precedes the backdrop. Tests assert `data-backdrop-hidden="false"` and ordering through emitted HTML positions. The test suite also confirms the dialog does not emit `aria-modal`; it uses `role="presentation"` on the viewport and `role="dialog"` on the popup.

### Toast Countdown Timing
Toast auto-dismiss counts down only on WASM targets. It reads `performance.now()` to obtain a monotonic interval delta, subtracts elapsed time only when the toast is not paused (hover or focused), pauses the CSS countdown animation via `--toast-countdown-width` and `data-paused`, and calls dismiss after reaching zero. If a dismissed item contains the active element, focus is moved to the nearest `t-toast-viewport`, which acts as the notification region. After dismissal begins, the element becomes inert and screen-reader accessible; if reduced motion is preferred, exit waits less aggressively, though the current Rust guard checks reduced motion before entering the timed exit path rather than disabling the entire countdown.

### Reduced Motion Support
Reduced motion preference is queried at runtime through `overlay_support::prefers_reduced_motion`, matching `(prefers-reduced-motion: reduce)`. It is consumed at least by:
- Tooltip explicit exit animation skip.
- Toast exit timeout suppression.
- Collapsible entry delay.
- Upstream CSS selectors such as `not(.reduce-motion)` and `reduce-motion`.
- Browser parity tests asserting normal motion before running animation evidence.

Upstream per-component motion classes disable or replace motion where appropriate:
- Buttons, icons, and actions include instant or no-transition rules when disabled.
- Switch and control thumbs transition along inline-axis inset.
- Skeleton shimmer is applied to animated skeletons under `_root_17v1i_1[data-animated]:after`.
- Avatar pulsing applies alternate opacity when data-pulsing is present.
- Popover, tooltip, menu, and toast popups swap timing functions or remove transitions when they have `data-ending-style`.

**Section sources**
- [animations.css:1-566](file://rust/crates/front-app/assets/animations.css#L1-L566)
- [overlay_support.rs:39-68](file://rust/crates/front-ui/src/components/overlay_support.rs#L39-L68)
- [dialog.rs:234-286](file://rust/crates/front-ui/src/components/dialog.rs#L234-L286)
- [popover.rs:477-511](file://rust/crates/front-ui/src/components/popover.rs#L477-L511)
- [tooltip.rs:194-214](file://rust/crates/front-ui/src/components/tooltip.rs#L194-L214)
- [select.rs:223-243](file://rust/crates/front-ui/src/components/select.rs#L223-L243)
- [toast.rs:48-114](file://rust/crates/front-ui/src/components/toast.rs#L48-L114)
- [test-animation-browser.mjs:153-265](file://rust/tools/test-animation-browser.mjs#L153-L265)

## Core Components
Most components share a consistent pattern:

- Props are strongly typed Leptos `#[prop]` parameters, often accepting signals for controlled state.
- Rendering uses Tailwind-style CSS classes prefixed with `t-`.
- Many components expose data attributes (`data-*`) for test hooks and CSS customization.
- Keyboard navigation and ARIA attributes are implemented where relevant to interactive behavior.
- Overlay-aware components integrate with shared overlay utilities and `overlay_portal`.
- Motion lifecycle relies on `data-starting-style`, `data-ending-style`, and `inert` on floating nodes.

Common constants and helper utilities referenced across components include `join_classes`, DOM ID helpers, theme variables, token enumerations, and icon references.

**Section sources**
- [button.rs:10-149](file://rust/crates/front-ui/src/components/button.rs#L10-L149)
- [components.rs:58-60](file://rust/crates/front-ui/src/components.rs#L58-L60)

## Architecture Overview

```mermaid
graph TB
    Application["Application using front-ui"]
    Button["Button"]
    IconButton["IconButton"]
    Input["Input"]
    Select["Select"]
    Toggle["Checkbox / Switch"]
    DataDisplay["Badge / Chip / Tag / Avatar"]
    Layout["SidePanel / Separator"]
    Navigation["Breadcrumb / Tabs / Menu / List Item"]
    Overlays["Dialog / Popover / Tooltip / Toast"]
    Complex["Table / Collapsible / Skeleton"]
    Motion["animations.css<br/>twenty-ui-motion"]

    Button --> IconButton
    IconButton --> Button
    Input --> Select
    Toggle --> Button
    DataDisplay --> Button
    Navigation --> Button
    Overlays --> Button
    Complex --> Button
    Overlays --> Motion
    Select --> Motion
    Popover --> Motion
    Tooltip --> Motion
    Dialog --> Motion
    Toast --> Motion
```

**Diagram sources**
- [button.rs:151-200](file://rust/crates/front-ui/src/components/button.rs#L151-L200)
- [icon_button.rs:77-162](file://rust/crates/front-ui/src/components/icon_button.rs#L77-L162)
- [input.rs:40-125](file://rust/crates/front-ui/src/components/input.rs#L40-L125)
- [select.rs:49-118](file://rust/crates/front-ui/src/components/select.rs#L49-L118)
- [animations.css:1-566](file://rust/crates/front-app/assets/animations.css#L1-L566)

The table and dialog systems also depend on overlay support and focus management utilities when running in the browser target.

## Detailed Component Analysis

### Button
The primary action control. It supports variant, color, size, width, loading, elevation, disabled state, click handler, optional icons, and custom class composition.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `variant` | `ButtonVariant` | `Outline` | Visual style among solid, outline, ghost, soft, link. |
| `color` | `ButtonColor` | `Neutral` | Palette among neutral, accent, danger, success, inherit. |
| `size` | `ButtonSize` | `Md` | Size among `Sm`, `Md`. |
| `full_width` | `bool` | `false` | Renders a full-width button when true. |
| `loading` | `bool` | `false` | Disables normal content and implies loading state. |
| `elevated` | `bool` | `false` | Applies elevated appearance. |
| `disabled` | `bool` | `false` | Disables interaction. |
| `on_click` | `Callback<MouseEvent>` | none | Click handler invoked when enabled. |
| `start_icon` | `AnyView` | none | Rendered before label content. |
| `end_icon` | `AnyView` | none | Rendered after label content. |
| `class` | `&'static str` | none | Additional class applied to root element. |

**Events and Handlers**

- `click`: Dispatched only if not disabled or loading. Custom handlers receive the underlying mouse event.

**Slot Content**
Children become the button label. Start and end icons are passed through dedicated props; there is no generic children slot for those regions.

**Styling Options**
- Root class includes `t-button`; loader content is hidden while loading.
- Classes for label and icon containers are exported.
- Validation rejects combination of `solid` variant with `inherit` color, returning `ButtonError::InheritSolid`.
- Motion layer provides instant background transitions and removes or replaces motion for disabled interactive roots.

**Accessibility Features**
- Disabled buttons emit the native `disabled` attribute.
- Loader state adds `aria-busy="true"`.
- Loader state does not add role semantics; it hides default content instead.

**Validation Rules**
- `ButtonState::new` constructs validated state from all props.
- `resolve_button` rejects invalid `solid` + `inherit` combination.

**Lifecycle Behavior**
- Loading state changes affect whether button content is visible.
- Class construction runs during render.

**Usage Examples (Leptos patterns)**
- Controlled toggle: bind a `Signal<bool>` to a boolean prop elsewhere and pass it to a component that internally calls `set_next.set(...)`.
- Icon button wrapper: combine start and end icons with label text or empty label when used as an icon-only button.
- Responsive sizing: select `ButtonSize::Sm` in small form layouts and `Md` elsewhere.

**Keyboard Navigation**
Native button semantics provide standard activation behavior.

**WAI-ARIA Compliance**
No explicit ARIA role; relies on native button semantics. Custom accessibility should be provided at application level.

**Section sources**
- [button.rs:10-149](file://rust/crates/front-ui/src/components/button.rs#L10-L149)
- [button.rs:151-200](file://rust/crates/front-ui/src/components/button.rs#L151-L200)
- [button.rs:201-371](file://rust/crates/front-ui/src/components/button.rs#L201-L371)

#### Composition with IconButton
IconButton extends Button and adds shape, icon size, and tooltip anchor support. It maps its own size enum to the shared button size.

```mermaid
classDiagram
    class Button {
        +variant
        +color
        +size
        +full_width
        +loading
        +elevated
        +disabled
        +on_click()
    }
    class IconButton {
        +icon_size
        +shape
        +variant
        +color
        +loading
        +tooltip()
    }
    IconButton --> Button : "shares classes and styling"
```

**Diagram sources**
- [button.rs:151-200](file://rust/crates/front-ui/src/components/button.rs#L151-L200)
- [icon_button.rs:13-76](file://rust/crates/front-ui/src/components/icon_button.rs#L13-L76)

**Section sources**
- [icon_button.rs:1-162](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L162)

### Input and InputGroup
A controlled or uncontrolled text input with size, variant, focus ring, grouping, type, name, placeholder, value signal, required/disabled flags, and change/input handlers. InputGroup wraps inputs with leading and trailing elements.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `size` | `InputSize` | `Md` | Small or medium input. |
| `variant` | `InputVariant` | `Default` | Default or plain visual style. |
| `has_focus_ring` | `bool` | `true` | Controls focus ring rendering via data attribute. |
| `grouped` | `bool` | `false` | Forces `Plain` variant and sets grouping data attribute. |
| `input_type` | `&'static str` | `text` | Native HTML input type. |
| `name` | `Option<&'static str>` | none | Form field name. |
| `placeholder` | `&'static str` | none | Placeholder text. |
| `value` | `Signal<String>` | empty string | Controlled value. |
| `required` | `bool` | `false` | Native required flag. |
| `disabled` | `bool` | `false` | Native disabled flag. |
| `on_input` | `Callback<String>` | none | Fired on input events. |
| `on_change` | `Callback<String>` | none | Fired on change events. |
| `class` | `&'static str` | none | Root element class suffix. |

**InputGroup Props**

| Prop | Type | Description |
|---|---|---|
| `children` | `Children` | Primary input node. |
| `size` | `InputSize` | Group size. |
| `start_element` | `AnyView` | Leading element rendered before children. |
| `end_element` | `AnyView` | Trailing element rendered after children. |
| `class` | `&'static str` | Root class suffix. |

**Events and Handlers**
Both `on_input` and `on_change` receive the current value. They are skipped when the input is disabled.

**Slots**
InputGroup provides `start_element`, `end_element`, and the main child slot.

**Styling Options**
- Root class is `t-input`; sizes map to `t-input-sm` / `t-input-md`.
- Variant and grouping are exposed through `data-variant` and `data-grouped`.
- Group root uses `t-inputGroup-root`, start `t-inputGroup-startElement`, and end `t-inputGroup-endElement`.

**Accessibility Features**
- Accepts native form attributes `type`, `name`, `placeholder`, `required`, `disabled`.
- Focus-ring presence is signaled through a data attribute but is styled externally.

**Validation Rules**
- If grouped is true, variant is forced to plain.
- Empty `input_type` becomes `text`.
- Tests verify builder-based controlled usage compiles.

**Usage Examples (Leptos patterns)**
- Control email input through a signal bound to both `value` and `on_input`.
- Wrap a lock icon in `start_element` and an exclamation indicator in `end_element`.

**Responsive Behavior**
Use `InputSize::Sm` in compact rows and `Md` otherwise.

**Section sources**
- [input.rs:1-227](file://rust/crates/front-ui/src/components/input.rs#L1-L227)

### Select
A listbox-styled selection trigger backed by `SelectItem` data. Its popup is mounted through `overlay_portal`, positioned by `position_popover`, and participates in Twenty motion lifecycle.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `placeholder` | `&'static str` | none | Shown when no selected item value exists. |
| `value` | `&'static str` | empty | Selected display value. |
| `open` | `bool` | false | Open/close state. |
| `size` | `InputSize` | default | Trigger size; reused from Input. |
| `items` | `Vec<SelectItem>` | empty | Options to display. |
| `group_label` | `&'static str` | none | Optional group label above separator. |
| `class` | `&'static str` | none | Positioner class suffix. |

**SelectItem Fields**

| Field | Type | Description |
|---|---|---|
| `label` | `String` | Displayed option label. |
| `selected` | `bool` | Whether the option appears selected. |
| `disabled` | `bool` | Whether the option is disabled. |

**Rendering Contract**
- Trigger button exposes `aria-haspopup="listbox"` and `aria-expanded`.
- Popup has `role="listbox"`.
- Items expose `role="option"`, `aria-selected`, and disabled marker.
- When `value` is empty, the placeholder is shown; otherwise the value replaces it.
- Popup is mounted outside the local gallery context and receives fixed positioning when opened.

**Motion Lifecycle**
- First open computes position in requestAnimationFrame and sets `entered`.
- Enter sets `data-starting-style`; close sets `data-ending-style` after mount.
- Popup remains closed in DOM until exit duration passes, then is removed.

**Styling Options**
Trigger composes the input class with select-specific classes:
- `t-select-trigger`, `t-select-value`, `t-select-icon`.
- Popup uses `t-select-positioner`, `t-select-popup`, `t-select-item`, `t-select-indicator`.
- Separators and group labels use `t-select-separator` and `t-select-groupLabel`.
- Exit animation uses a short ease-out transition similar to other overlays.

**Accessibility Features**
- Uses `listbox` role and semantic attributes rather than native `<select>`.
- Selected value updates `aria-selected` on items.
- `inert` hides the popup when closed.

**Usage Examples (Leptos patterns)**
- Build a list of `SelectItem::new(...)` and set one item's `selected = true`.
- Control popup open state with a local signal passed to `open`.

**Section sources**
- [select.rs:1-185](file://rust/crates/front-ui/src/components/select.rs#L1-L185)
- [select.rs:223-300](file://rust/crates/front-ui/src/components/select.rs#L223-L300)

### Dialog and Modal
The modal system provides portal-based dialogs with focus trapping, scroll locking, backdrop, viewport theming, size-controlled width, internal or controlled open state, and enter/exit animation coordination.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `title` | `TextProp` | none | Header title. |
| `description` | `&'static str` | none | Optional description. |
| `size` | `ModalSize` | `Md` | Sm, compact, md, lg, xl, fullscreen. |
| `open` | `Option<Signal<bool>>` | none | External open state; makes dialog controlled. |
| `default_open` | `bool` | false | Initial internal open state. |
| `on_open_change` | `Callback<bool>` | none | Request open/close change. |
| `children` | `Option<ChildrenFn>` | none | Body content. |
| `footer` | `Option<ChildrenFn>` | none | Footer content. |
| `backdrop` | `bool` | true | Whether to render backdrop. |
| `class` | `&'static str` | none | Popup class suffix. |

**Lifecycle Behavior**
- On open: mounts viewport, pushes overlay, locks scroll, records previous focus, focuses first actionable element inside popup.
- On close: restores focus, removes overlay, releases scroll, resets mounted state after delay.
- Animation enters once and does not restart unnecessarily.
- Non-WASM targets skip overlay logic and expose a simplified close request.

**Motion Attributes**
- Backdrop renders `data-starting-style` and `data-ending-style`.
- Popup root renders `data-starting-style` and `data-ending-style`.
- Viewport renders `data-state="open"` or `"closed"`, `data-backdrop-hidden`, and `inert` when closed.

**Backdrop and Z-Index Order**
Backdrop is emitted before the viewport so the dialog popup can be ordered above the backdrop without relying solely on descendant ordering. Tests validate this by comparing emitted backdrop and viewport markup order.

**Accessibility Features**
- Manages focus trap and modal background visibility via shared overlay utilities.
- Restores focus on close.
- Uses themed viewport to align color scheme with application state.
- Uses `role="dialog"` on popup and `role="presentation"` on viewport; not `aria-modal`.

**Usage Examples (Leptos patterns)**
- Controlled: store `Signal<bool>` and pass both `open` and `on_open_change`.
- Uncontrolled: pass `default_open=true` and call `set_internal_open` through `on_open_change`.

**Section sources**
- [dialog.rs:1-386](file://rust/crates/front-ui/src/components/dialog.rs#L1-L386)

### Table
A virtualized record table supporting selectable rows, checkboxes, sorting, custom cell rendering, and skeleton loading rows.

**Key Constants**

| Constant | Value | Meaning |
|---|---|---|
| `ROW_SLOT_COUNT` | 240 | Number of rows rendered per slot window. |
| `RECORDS_PER_PAGE` | 10 | Pages used for overscan calculation. |
| `OVERSCAN_PAGES` | 7 | Extra pages considered around current view. |
| `ROW_HEIGHT` | 32px | Fixed row height. |
| `COLUMN_MIN_WIDTH` | 104px | Minimum column width. |
| `CHECKBOX_COLUMN_WIDTH` | 32px | Column checkbox cell width. |
| `TABLE_HORIZONTAL_CELL_MARGIN` | 8px | Horizontal margin between header cells. |
| `TABLE_HORIZONTAL_CELL_PADDING` | 8px | Horizontal padding in cell content. |

**Structures**

| Name | Purpose |
|---|---|
| `TableColumn` | Defines column key, label, and width. |
| `TableRow` | Defines row id and JSON-like cell values. |
| `SlotWindow` | Computes which row indices to render. |

**Props**

`TableHeaderCell`
| Prop | Type | Description |
|---|---|---|
| `column` | `TableColumn` | Column metadata. |
| `on_sort` | `Callback<String>` | Required when sortable; receives column key. |
| `sortable` | `bool` | Whether header cell is clickable. |
| `sort_active` | `bool` | Current sort key. |
| `sort_ascending` | `bool` | Sort direction. |

`TableRowSkeleton`
| Prop | Type | Description |
|---|---|---|
| `row_index` | `usize` | Virtual row index. |
| `columns` | `Vec<TableColumn>` | Column layout. |
| `selected` | `bool` | Selection highlight. |
| `checkbox` | `bool` | Shows checkbox placeholder. |

`TableDataRow`
| Prop | Type | Description |
|---|---|---|
| `row_index` | `usize` | Virtual index. |
| `row` | `TableRow` | Cell data. |
| `columns` | `Vec<TableColumn>` | Columns. |
| `selected` | `bool` | Selection state. |
| `checkbox` | `bool` | Checkbox cell. |
| `interactive` | `bool` | Adds tabindex and hover class. |
| `on_select` | `Callback<(String, bool)>` | Row checkbox change. |
| `on_row_click` | `Callback<String>` | Row activation. |
| `render_cell` | `Callback<(usize, usize, Value), AnyView>` | Custom cell renderer. |

`RecordTable`
| Prop | Type | Description |
|---|---|---|
| `columns` | `Vec<TableColumn>` | Head and body columns. |
| `total_rows` | `usize` | Virtual table height. |
| `scroll_top` | `usize` | Scroll position driving slot window. |
| `checkbox_column` | `bool` | Show selection column. |
| `data` | `Option<Vec<TableRow>>` | Rows; otherwise skeleton rows are shown. |
| `selected_ids` | `BTreeSet<String>` | Selected rows. |
| `on_select` | `Callback<(String, bool)>` | Selection callback. |
| `on_row_click` | `Callback<String>` | Row click callback. |
| `on_sort` | `Callback<String>` | Sorting request. |
| `sort_column` | `Option<String>` | Active column. |
| `sort_ascending` | `bool` | Sort direction. |
| `render_cell` | `Callback<(usize, usize, Value), AnyView>` | Default cell fallback. |

**Accessibility Features**
- Header cells emit `aria-sort` with ascending/descending values when sorted.
- Row checkboxes announce selection context through aria-label text.
- Interactive rows receive `tabindex="0"` and respond to Enter.
- Rows expose `aria-selected` and `data-row-id`.

**Virtualization Logic**
The visible window computes `first_row_index` and `slot_count` based on scroll position and fixed row height, then renders only enough slots to avoid jank. Skeleton rows fill gaps when user data is absent.

**Styling Options**
- Classes include `t-table`, `t-table-head`, `t-table-body`, `t-table-row`, `t-table-cell`, checkbox cell class, and header cell class.
- Inline styles apply row height, transform offset, column min-width, margins, and paddings.

**Usage Examples (Leptos patterns)**
- Provide a vector of columns built with `TableColumn::new(key, label)`.
- Bind `scroll_top` to a scroll container and pass it to `RecordTable`.
- Implement `render_cell` to serialize JSON, format dates, or render chips/buttons.

**Section sources**
- [table.rs:1-179](file://rust/crates/front-ui/src/components/table.rs#L1-L179)
- [table.rs:180-380](file://rust/crates/front-ui/src/components/table.rs#L180-L380)
- [table.rs:381-542](file://rust/crates/front-ui/src/components/table.rs#L381-L542)

### Tabs
Tabs provide controlled or internal tab/panel pairs, multiple orientations, keep-mounted panels, and robust keyboard navigation.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `default_value` | `&'static str` | none | Initial panel when uncontrolled. |
| `value` | `Option<Signal<String>>` | none | Controlled panel key. |
| `on_value_change` | `Callback<String>` | none | Panel selection change. |
| `keep_mounted` | `bool` | false | Keep mounted panels instead of removing DOM nodes. |
| `orientation` | `TabOrientation` | Horizontal | Horizontal or vertical layout. |

**Enums**
- `TabSize`: Compact, Small, Medium.
- `TabVariant`: Plain, Filled.
- `TabOrientation`: Horizontal, Vertical.

**Context Model**
Tabs creates a shared context containing prefix, selected panel, controlled state, change callback, mount policy, and orientation. Panel ID generation safely escapes values into hex segments.

**Navigation Algorithm**
- Arrow keys navigate between adjacent enabled tabs according to orientation.
- Home/End jump to first/last tab.
- Looping may be configured depending on surrounding callers.
- Direction reverses appropriately in right-to-left environments.

**Accessibility Features**
- Generates unique tab and panel IDs linked through ARIA attributes.
- Prevents destructive tab-key navigation by treating Tab navigation within the tabbed interface as part of the implementation.

**Styling Options**
Root class `t-tabs-root` contains list, tab, content, panel, and indicator elements with data-driven orientation styling.

**Usage Examples (Leptos patterns)**
- Pass a `Signal<String>` from parent state and forward `on_value_change` into the setter.
- Set `keep_mounted=true` when tab content retains expensive state that should survive switching.

**Section sources**
- [tabs.rs:1-731](file://rust/crates/front-ui/src/components/tabs.rs#L1-L731)

### Badge
A decorative label for status, counts, or short annotations.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `label` | `&'static str` | none | Static label. |
| `children` | `Option<Children>` | none | Allows rich badge content. |
| `tone` | `BadgeTone` | Neutral | Semantic tone among neutral, accent, success, warning, danger. |
| `variant` | `BadgeVariant` | Soft | Solid, outline, soft. |
| `size` | `BadgeSize` | Md | Small or medium. |
| `class` | `&'static str` | none | Suffix to `t-badge`. |

**Rendering Contract**
- Defaults to label if no children are supplied.
- Emits data attributes for tone, variant, and size.

**Section sources**
- [badge.rs:1-147](file://rust/crates/front-ui/src/components/badge.rs#L1-L147)

### Avatar
Displays an image with a deterministic initial fallback, pulsing state, optional ring, and theme-derived colors.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `name` | `&'static str` | none | Used for initials and hash-based color. |
| `size` | `AvatarSize` | Md | Xxl, Xl, Lg, Md, Sm, Xs. |
| `shape` | `AvatarShape` | Square | Square, rounded square, circle. |
| `variant` | `AvatarVariant` | Soft | Soft or outline. |
| `image_url` | `&'static str` | none | Image source. |
| `pulsing` | `bool` | false | Indicates activity. |
| `ring` | `bool` | false | Shows outline border ring. |
| `class` | `&'static str` | none | Suffix to root class. |

**Computed Values**
- Initial character comes from trimmed name; empty names produce an empty fallback.
- Hash-based hue selects from predefined hues.
- Size maps both width and font size.
- Outline variant uses explicit border.

**Accessibility Features**
- Fallback initials are marked `aria-hidden="true"`.
- Image alt text uses `name`.

**Motion**
Pulsing triggers an alternate opacity animation keyed by upstream motion class for `_avatarPulsing_1bbob_1`.

**Styling Options**
Root class `t-avatar-root` carries computed inline styles setting width, font size, and CSS variables for text color, background color, and optional border. Data attributes mark size, shape, pulsing, and ring state.

**Section sources**
- [avatar.rs:1-200](file://rust/crates/front-ui/src/components/avatar.rs#L1-L200)
- [avatar.rs:201-288](file://rust/crates/front-ui/src/components/avatar.rs#L201-L288)

### Checkbox
Native-style checkbox wrapped in accessible markup.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `checked` | `Signal<bool>` | none | Required controlled state. |
| `on_change` | `Callback<bool>` | none | Checked-state change. |
| `label` | `&'static str` | none | Visible label. |
| `disabled` | `bool` | false | Native disabled state. |
| `required` | `bool` | false | Native required state. |
| `name` | `Option<&'static str>` | none | Form field name. |
| `class` | `&'static str` | none | Suffix to `t-checkbox`. |

**Events and Handlers**
Change event fires only when not disabled. Handler receives the new checked boolean.

**Accessibility Features**
- Wrapped label associates text with the input.
- Supports standard form attributes and change bubbling.

**Section sources**
- [checkbox.rs:1-102](file://rust/crates/front-ui/src/components/checkbox.rs#L1-L102)

### Chip
A versatile inline content carrier with variant, shape, size, color, weight, optional divider, truncate mode, and clickable modifier.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `children` | `Children` | none | Required chip label. |
| `variant` | `ChipVariant` | Plain | Solid, soft, ghost, plain, outline. |
| `shape` | `ChipShape` | Square | Square or round. |
| `size` | `ChipSize` | Sm | Small or medium. |
| `color` | `ChipColor` | Primary | Primary or secondary. |
| `weight` | `ChipWeight` | Regular | Regular or medium. |
| `start_element` | `AnyView` | none | Left decoration. |
| `end_element` | `AnyView` | none | Right decoration. |
| `end_element_divider` | `bool` | false | Shows separator before end element. |
| `truncate` | `bool` | false | Enables truncation styling. |
| `clickable` | `bool` | false | Marks chip as interactive. |
| `class` | `&'static str` | none | Suffix to `t-chip`. |

**Data Attributes**
Variants, shape, size, color, weight, truncate, and clickable are all emitted through `data-*` attributes.

**Section sources**
- [chip.rs:1-209](file://rust/crates/front-ui/src/components/chip.rs#L1-L209)

### Breadcrumb
Semantic breadcrumb navigation with ordered list, current page marking, and separators.

**Props**

| Prop | Type | Description |
|---|---|---|
| `items` | `Vec<BreadcrumbItem>` | List of items. |
| `class` | `&'static str` | Suffix to root nav class. |

**BreadcrumbItem Fields**

| Field | Type | Description |
|---|---|---|
| `label` | `String` | Link or current-page label. |
| `href` | `String` | URL; empty means current page. |

**Construction Helpers**
- `BreadcrumbItem::new(label, href)` creates navigable item.
- `BreadcrumbItem::current(label)` marks last item with empty href and `aria-current="page"`.

**Accessibility Features**
- Root is `<nav>` with `aria-label="Breadcrumb"`.
- Last item gets `aria-current="page"`.
- Separators use `aria-hidden="true"`.

**Section sources**
- [breadcrumb.rs:1-158](file://rust/crates/front-ui/src/components/breadcrumb.rs#L1-L158)

### Collapsible
Collapsible section exposing trigger/content slotted APIs and stateful ARIA linkage.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `trigger` | `AnyView` | none | Required trigger node. |
| `content` | `AnyView` | none | Required region content. |
| `open` | `Signal<bool>` | none | Required controlled state. |
| `on_open_change` | `Callback<bool>` | none | Requests toggled state. |
| `class` | `&'static str` | none | Suffix to `t-collapsible`. |
| `id` | `&'static str` | none | Base id generator; defaults to unique id. |

**Accessibility Features**
- Trigger has `aria-expanded` and `aria-controls`.
- Content region has `role="region"`, `aria-labelledby`, and `hidden` when closed.

**Motion Behavior**
Reduced motion disables the delayed exit wait, allowing the collapsible to close immediately. The upstream motion classes animate panel height and opacity when dimension data indicates a dimensional transition.

**Section sources**
- [collapsible.rs:1-144](file://rust/crates/front-ui/src/components/collapsible.rs#L1-L144)

### Menu
Menu dropdown with placement, grouped sections, optional header, selected item tracking, focus management, typeahead matching, and controlled open state.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `items` | `Vec<MenuItemDef>` | none | Menu actions. |
| `open` | `Option<Signal<bool>>` | none | Controlled open state. |
| `default_open` | `bool` | false | Initial internal open state. |
| `trigger_ref` | `Option<NodeRef<Button>>` | none | Trigger element reference. |
| `placement` | `MenuPlacement` | BottomStart | Placement among bottom/top variants. |
| `group_label` | `&'static str` | none | Group label. |
| `header` | `Option<AnyView>` | none | Optional menu header. |
| `class` | `&'static str` | none | Suffix to root class. |
| `aria_label` | `&'static str` | none | Accessible label. |
| `on_select` | `Callback<String>` | none | Item label selection. |
| `on_close` | `Callback<()>` | none | Close callback. |

**MenuItemDef Fields**

| Field | Type | Default | Description |
|---|---|---|---|
| `label` | `String` | none | Menu item label. |
| `selected` | `bool` | false | Marks item as selected. |
| `disabled` | `bool` | false | Disables keyboard focus. |
| `accent` | `&'static str` | `"default"` | Accent category. |
| `icon` | `Option<&'static str>` | none | Icon identifier. |

**Navigation Algorithms**
- Arrow Up/Down moves between non-disabled items.
- Home/End jumps to first or last enabled item.
- Typeahead matches prefixes over non-disabled items, optionally wrapping.
- Previous focused element is restored on close.

**Motion Lifecycle**
Like other overlays, menu items use `data-starting-style` and `data-ending-style` for entrance and exit transitions. Tests verify menu open shows `state="open"`, opacity transition duration is approximately `0.15s`, exit sets an ending marker, closes pointer events, and finally sets `hidden`.

**Section sources**
- [menu.rs:1-563](file://rust/crates/front-ui/src/components/menu.rs#L1-L563)

### Popover
Floating content positioned around a trigger, with placement strategy, viewport clamping, portal handling, focus management, and controlled open state.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `trigger` | `AnyView` | none | Node to anchor. |
| `content` | `ChildrenFn` | none | Popover body. |
| `open` | `Option<Signal<bool>>` | none | Controlled open state. |
| `default_open` | `bool` | false | Internal initial open. |
| `on_open_change` | `Callback<bool>` | none | Change request. |
| `placement` | `PopoverPlacement` | BottomStart | Relative positioning strategy. |
| `class` | `&'static str` | none | Suffix to popover class. |
| `id` | `&'static str` | none | Unique base id. |

**Placement Algorithm**
Computes side and alignment, prefers requested placement if it fits with padding, otherwise flips sides. Clamps left/top inside viewport bounds and sets fixed coordinates. Also writes `data-side` and `data-align`.

**Portal and Motion Contract**
Popovers are mounted through `overlay_portal`, marked inert while closed, and participate in motion lifecycle using `data-starting-style` and `data-ending-style`.

**Section sources**
- [popover.rs:1-615](file://rust/crates/front-ui/src/components/popover.rs#L1-L615)

### Switch
Accessible toggle represented as a button with `role="switch"`.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `checked` | `Signal<bool>` | none | Controlled checked state. |
| `on_change` | `Callback<bool>` | none | Toggle callback. |
| `label` | `&'static str` | none | Label exposed as `aria-label`. |
| `disabled` | `bool` | false | Disables interaction. |
| `class` | `&'static str` | none | Suffix to `t-switch`. |

**Accessibility Features**
- Button role is `switch`.
- `aria-checked` reflects current state.
- Visual thumb is hidden from assistive technology.
- Label is mapped to `aria-label` rather than duplicated text.

**Motion Behavior**
Thumb transitions use `transition: inset-inline-start ... var(--t-animation-duration-normal) ease`. Disabled switch controls disable the transition per upstream motion contract.

**Section sources**
- [switch.rs:1-99](file://rust/crates/front-ui/src/components/switch.rs#L1-L99)

### Tag
Styled content tag with theme-colored backgrounds and border style controls. Color input is asserted at runtime.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `children` | `Children` | none | Required text content. |
| `color` | `&'static str` | gray | Valid theme hue or `transparent`. |
| `variant` | `TagVariant` | Soft | Soft, outline, ghost, solid. |
| `weight` | `TagWeight` | Regular | Regular or medium. |
| `border_style` | `TagBorderStyle` | Solid | Solid, dashed, dotted. |
| `start_icon` | `Option<AnyView>` | none | Decorative icon. |
| `truncate` | `bool` | false | Enable truncation marker. |
| `class` | `&'static str` | none | Suffix to `t-tag`. |

**Validation Rules**
- Unknown color causes assertion failure.
- Valid colors come from theme hues plus `transparent`.

**Styling Options**
Uses CSS custom properties for background, text color, and border style. Transparent color overrides background and uses secondary font color.

**Section sources**
- [tag.rs:1-196](file://rust/crates/front-ui/src/components/tag.rs#L1-L196)

### Textarea
Multiline text input mirroring the Input API, but focused on multi-line content.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `value` | `Signal<String>` | none | Controlled content. |
| `on_input` | `Callback<String>` | none | Input event handler. |
| `on_change` | `Callback<String>` | none | Change event handler. |
| `placeholder` | `&'static str` | none | Placeholder text. |
| `rows` | `Option<u32>` | none | Number of visible rows. |
| `disabled` | `bool` | false | Native disabled state. |
| `required` | `bool` | false | Native required state. |
| `name` | `Option<&'static str>` | none | Form field name. |
| `class` | `&'static str` | none | Suffix to `t-textarea`. |

**Accessibility Features**
- Supports standard textarea attributes and events.
- Skips disabled event propagation.

**Section sources**
- [textarea.rs:1-108](file://rust/crates/front-ui/src/components/textarea.rs#L1-L108)

### Toast
Notification messages with automatic animation on the WebAssembly target, configurable tone, dismiss callback, optional description, body content, duration, and global viewport.

**Viewport**
`ToastViewport` renders a globally positioned region with `role="region"`, `aria-label="Notifications"`, and a high z-index.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `title` | `String` | none | Primary message. |
| `description` | `&'static str` | none | Secondary detail. |
| `children` | `Option<Children>` | none | Optional body content. |
| `tone` | `ToastTone` | Info | Info, success, warning, error. |
| `on_dismiss` | `Callback<()>` | none | Dismiss callback. |
| `duration` | `Option<u32>` | none | Auto-dismiss duration hint. |
| `class` | `&'static str` | none | Suffix to toast root. |

**ToastTone Behavior**
Each tone maps to:
- Alert classification for error.
- Icon name and accessibility label.
- Icon color and countdown progress color.

**Motion Lifecycle**
- Animated grid rows, opacity, and translation occur over 500ms in the upstream motion layer.
- The internal countdown bar animates width linearly according to `--toast-countdown-duration`.
- Pausing is exposed via `data-paused` on the countdown element.

**Monotonic Countdown and Focus Safety**
On WASM, countdown uses `performance.now()` to compute elapsed intervals. When a toast begins dismissal, focus is moved to the toast’s viewport if the currently focused element is inside the toast; otherwise the active element is blurred. The exiting item becomes inert and screen-reader inaccessible.

**Section sources**
- [toast.rs:1-379](file://rust/crates/front-ui/src/components/toast.rs#L1-L379)

### Tooltip
Decorative floating annotation with title, description, optional icon, side placement, and explicit open control.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `content` | `&'static str` | none | Fallback label when neither title nor description is provided. |
| `title` | `&'static str` | none | Title text. |
| `description` | `&'static str` | none | Description text. |
| `icon` | `Option<ChildrenFn>` | none | Optional icon. |
| `side` | `TooltipSide` | Right | Top, right, bottom, left. |
| `open` | `Option<Signal<bool>>` | none | Explicitly shows tooltip. |
| `on_open_change` | `Callback<bool>` | none | Change callback. |
| `with_exit_animation` | `bool` | false | Enables exit delay behavior. |
| `class` | `&'static str` | none | Suffix to popup class. |

**Rendering Contract**
- Has `role="tooltip"`.
- Uses semantic background tokens via CSS variables.
- Positioner emits `data-side`.
- Content div reveals title/description or falls back to `content`.

**Portal and Motion**
- Popup is mounted through `overlay_portal`.
- Positioned with `position_popover` on mount and resize/scroll.
- Exit animation skips the 150 ms delay if reduced motion is preferred.
- Popup participates in `data-starting-style` / `data-ending-style` lifecycle.

**Section sources**
- [tooltip.rs:1-312](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L312)

### IconButton
Action button intended for icon-only interfaces. It integrates Button styling and can wrap itself in a tooltip anchor.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `children` | `Children` | none | Icon content. |
| `size` | `IconButtonSize` | Md | Xs, Sm, Md. |
| `shape` | `IconButtonShape` | Square | Square or round. |
| `variant` | `ButtonVariant` | Ghost | Reuses Button variant enum. |
| `color` | `ButtonColor` | Neutral | Reuses Button color enum. |
| `disabled` | `bool` | false | Disables interaction. |
| `loading` | `bool` | false | Makes button disabled and emits loading marker. |
| `tooltip` | `&'static str` | none | If provided, wraps button in tooltip anchor. |
| `class` | `&'static str` | none | Suffix to root class. |

**Behavior**
- Maps `IconButtonSize` to effective Button size; Xs and Sm both resolve to button size Sm.
- `data-icon-size` preserves original icon size regardless of resolved button size.
- When tooltip is present, the inner button receives the tooltip text through `data-tooltip` and `aria-label` on the anchor.

**Section sources**
- [icon_button.rs:1-162](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L162)

### ListItem
Selectable, navigable, or clickable list row compatible with list-based menus and tables.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `title` | `&'static str` | none | Required title. |
| `description` | `&'static str` | none | Optional description. |
| `href` | `Option<&'static str>` | none | Renders link when present. |
| `selected` | `bool` | false | Selection state. |
| `disabled` | `bool` | false | Disabled state. |
| `on_click` | `Callback<MouseEvent>` | none | Click callback. |
| `class` | `&'static str` | none | Suffix to `t-list-item`. |

**Rendering Rules**
- Disabled row renders a non-interactive span with `aria-disabled`.
- Enabled row with href renders an `<a>` link.
- Enabled row without href renders a `<button type="button">`.
- Root has `role="row"` and `role="cell"` semantics.

**Section sources**
- [list_item.rs:1-154](file://rust/crates/front-ui/src/components/list_item.rs#L1-L154)

### Separator
Visual divider that can be either decorative or semantic.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `orientation` | `SeparatorOrientation` | Horizontal | Horizontal or vertical. |
| `decorative` | `bool` | true | Treats separator as decoration by default. |
| `class` | `&'static str` | none | Suffix to `t-separator`. |

**Accessibility Behavior**
- Decorative separators emit `aria-hidden="true"` and no role.
- Non-decorative separators expose `role="separator"` and `aria-orientation`.

**Section sources**
- [separator.rs:1-83](file://rust/crates/front-ui/src/components/separator.rs#L1-L83)

### SidePanel and NavigationDrawer
Layout primitives providing expandable side panels and collapsible navigation drawers. Widths are constrained at runtime.

**Constants**

| Constant | Value | Purpose |
|---|---:|---|
| `APP_HEADER_HEIGHT` | 48px | App header height. |
| `SIDE_PANEL_MIN_WIDTH` | 320px | Minimum side panel width. |
| `SIDE_PANEL_MAX_WIDTH` | 600px | Maximum side panel width. |
| `SIDE_PANEL_DEFAULT_WIDTH` | 400px | Default expanded width. |
| `NAVIGATION_DRAWER_MIN_WIDTH` | 180px | Drawer minimum. |
| `NAVIGATION_DRAWER_MAX_WIDTH` | 350px | Drawer maximum. |
| `NAVIGATION_DRAWER_DEFAULT_WIDTH` | 220px | Expanded drawer width. |
| `NAVIGATION_DRAWER_COLLAPSED_WIDTH` | 48px | Collapsed width. |
| `MOBILE_VIEWPORT` | 768px | Mobile breakpoint constant. |

**Props**

`AppHeader`
- Children slot.
- Fixed 48px block size.

`SidePanel`
| Prop | Type | Default | Description |
|---|---|---|---|
| `open` | `bool` | false | Controls wrapper width. |
| `width` | `Option<u32>` | 400 | Expanded width. |
| `children` | `Option<Children>` | none | Panel content. |
| `class` | `&'static str` | none | Suffix to `t-sidePanel`. |

`NavigationDrawer`
| Prop | Type | Default | Description |
|---|---|---|---|
| `collapsed` | `bool` | false | Collapses to narrow width. |
| `children` | `Option<Children>` | none | Drawer content. |

**Validation**
Side panel width must fall within `SIDE_PANEL_MIN_WIDTH..=SIDE_PANEL_MAX_WIDTH`; invalid widths panic.

**Accessibility Features**
- Navigation drawer has `aria-label="Navigation"`.
- Side panel wrapper sets `inert` when closed.

**Responsive Behavior**
Wrapper collapses to zero width when closed; aside keeps its design width behind the scenes.

**Section sources**
- [side_panel.rs:1-169](file://rust/crates/front-ui/src/components/side_panel.rs#L1-L169)

### Skeleton
Placeholder shape representing pending content. It is a lightweight structural primitive consumed by skeleton rows and other loading states.

**Props**

| Prop | Type | Default | Description |
|---|---|---|---|
| `width` | `&'static str` | none | Inline width style. |
| `height` | `&'static str` | none | Inline height style. |
| `border_radius` | `&'static str` | none | Inline border-radius style. |
| `base_color` | `&'static str` | none | Background base color token. |
| `highlight_color` | `&'static str` | none | Shimmer highlight color token. |
| `animated` | `bool` | true | Enables shimmer animation. |
| `layout` | `&'static str` | block | Block or inline layout. |
| `class` | `&'static str` | none | Suffix added after the static `skeleton` class. |

**Attributes and Styles**
- Class: `skeleton`, followed by caller-provided class suffix.
- Attributes: `data-skeleton=""`, `data-animated` when true, `data-layout`.
- Styles: inline `width`, `height`, `border-radius`, `--skeleton-base-color`, `--skeleton-highlight-color`.
- Inline layout inserts a zero-width non-breaking space.
- Element is `aria-hidden="true"`.

**Shimmer Animation Contract**
Animated skeletons trigger an infinitely repeating shimmer pseudo-element. Test harness validates that the computed animation name is `_skeletonShimmer_17v1i_1`, duration is `1.5s`, timing function is `ease-in-out`, and iteration count is infinite.

**Usage Examples (Leptos patterns)**
- Replace heavy loading widgets with static skeleton shapes during first render.
- Bind `animated=false` when displaying pre-rendered or cached content where shimmer is unnecessary.
- Supply `base_color` and `highlight_color` to match theme tokens for consistent loading appearance.

**Section sources**
- [skeleton.rs:1-89](file://rust/crates/front-ui/src/components/skeleton.rs#L1-L89)
- [animations.css:1-566](file://rust/crates/front-app/assets/animations.css#L1-L566)

### Citations
Contains upstream contracts mapping UI components to their reference implementations and classes, enabling parity verification and documentation tracing.

**Contract Surface**
- `CLASS_CONTRACTS`: array of `(component_name, path_with_upstream_location_and_classes)`.
- `TOKEN_SHEET_CONTRACT`: reference to theme token files and scoping rules.
- Test asserts coverage of listed components and validates citation path structure.

**Section sources**
- [citations.rs:1-107](file://rust/crates/front-ui/src/components/citations.rs#L1-L107)

## Dependency Analysis

```mermaid
graph LR
    Shared["Shared helpers<br/>join_classes / next_dom_id"]
    Theme["Theme / Tokens"]
    Icons["Icons"]
    OverlaySupport["overlay_support<br/>portal / prefers_reduced_motion"]
    Motion["twenty-ui-motion CSS"]
    Button["Button"]
    IconButton["IconButton"]
    Input["Input"]
    Select["Select"]
    Checkbox["Checkbox"]
    Switch["Switch"]
    Avatar["Avatar"]
    Dialog["Dialog"]
    Popover["Popover"]
    Menu["Menu"]
    Tabs["Tabs"]
    Table["Table"]
    Toast["Toast"]
    Tooltip["Tooltip"]
    Skeleton["Skeleton"]

    Button --> Shared
    IconButton --> Button
    IconButton --> Shared
    Input --> Shared
    Select --> Input
    Select --> Shared
    Select --> OverlaySupport
    Select --> Motion
    Checkbox --> Shared
    Switch --> Shared
    Switch --> Motion
    Avatar --> Shared
    Avatar --> Theme
    Dialog --> OverlaySupport
    Dialog --> Motion
    Popover --> OverlaySupport
    Popover --> Motion
    Menu --> OverlaySupport
    Menu --> Motion
    Tabs --> Shared
    Table --> Shared
    Table --> OverlaySupport
    Toast --> Motion
    Tooltip --> OverlaySupport
    Tooltip --> Motion
    Skeleton --> Shared
    Skeleton --> Motion
```

**Diagram sources**
- [button.rs:108-149](file://rust/crates/front-ui/src/components/button.rs#L108-L149)
- [input.rs:1-40](file://rust/crates/front-ui/src/components/input.rs#L1-L40)
- [avatar.rs:1-20](file://rust/crates/front-ui/src/components/avatar.rs#L1-L20)
- [dialog.rs:1-40](file://rust/crates/front-ui/src/components/dialog.rs#L1-L40)
- [popover.rs:1-40](file://rust/crates/front-ui/src/components/popover.rs#L1-L40)
- [select.rs:1-20](file://rust/crates/front-ui/src/components/select.rs#L1-L20)
- [toast.rs:1-25](file://rust/crates/front-ui/src/components/toast.rs#L1-L25)
- [tooltip.rs:1-20](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L20)
- [overlay_support.rs:39-68](file://rust/crates/front-ui/src/components/overlay_support.rs#L39-L68)
- [animations.css:1-566](file://rust/crates/front-app/assets/animations.css#L1-L566)

**Coupling Notes**
- Many lightweight components import only `join_classes` from button to reuse class composition.
- Overlay-aware components depend on shared overlay utilities only under `target_arch = "wasm32"`.
- Avatar depends on theme tokens for palette and P3 colors.
- Table and dialog rely on keyboard and focus helpers for interaction safety.
- Floating overlays share positioning, portal mounting, reduced motion detection, and Twenty motion lifecycle attributes.

## Performance Considerations
- Virtualized table minimizes DOM work by rendering only the current `SlotWindow` plus overscan buffer.
- Fixed row heights make scrolling calculations predictable and reduce layout thrash.
- Token-based class naming avoids complex conditional class chains.
- Popovers compute position based on bounding rectangles and viewport dimensions; prefer keeping placement reasonable to minimize recalculations.
- Dialog animations use `requestAnimationFrame` and do not repeatedly force layout when entering.
- Avoid unnecessary recomputation by controlling state at a higher layer and passing immutable strings where possible.
- Large static arrays of class contract citations incur minimal compile-time cost and enable parity tests.
- Toast countdown uses performance ticks rather than repeated long-running timers, reducing drift.
- Skeleton shimmer avoids expensive reflows and delegates animation entirely to CSS.

## Troubleshooting Guide

### Common Validation Errors
- **Button**: Passing `ButtonVariant::Solid` with `ButtonColor::Inherit` returns `InheritSolid` error. Use another variant.
- **Tag**: Unknown color triggers assertion because only theme hues or transparent are accepted.
- **SidePanel**: Width outside `[320, 600]` panics during render. Clamp user-provided width.

**Section sources**
- [button.rs:108-149](file://rust/crates/front-ui/src/components/button.rs#L108-L149)
- [tag.rs:120-171](file://rust/crates/front-ui/src/components/tag.rs#L120-L171)
- [side_panel.rs:60-113](file://rust/crates/front-ui/src/components/side_panel.rs#L60-L113)

### State Management Issues
- Do not pass both a mutated internal signal and external control incorrectly. Controlled components accept an external `open`/`value`/`checked` signal and should manage state externally.
- Use `on_open_change`, `on_value_change`, or `on_change` handlers to sync upstream state.

**Section sources**
- [dialog.rs:65-140](file://rust/crates/front-ui/src/components/dialog.rs#L65-L140)
- [tabs.rs:130-200](file://rust/crates/front-ui/src/components/tabs.rs#L130-L200)
- [collapsible.rs:32-62](file://rust/crates/front-ui/src/components/collapsible.rs#L32-L62)

### Keyboard and Accessibility Gaps
- Custom popovers and menus must ensure focus trapping, escape handling, and restoration of previous focus. Rely on the shared overlay support when available.
- Ensure forms expose proper labels, roles, and states via props rather than relying only on visual cues.

**Section sources**
- [dialog.rs:140-386](file://rust/crates/front-ui/src/components/dialog.rs#L140-L386)
- [menu.rs:210-563](file://rust/crates/front-ui/src/components/menu.rs#L210-L563)
- [popover.rs:180-615](file://rust/crates/front-ui/src/components/popover.rs#L180-L615)

### Animation and Motion Expectations
- If a popup disappears immediately, verify it is mounted through `overlay_portal`, `data-starting-style` was removed, and exit animation is not prevented by reduced motion.
- Skeleton shimmer is only applied when `animated=true`; check `data-animated` and the upstream `_skeletonShimmer_17v1i_1` keyframe rule.
- Dialog backdrop must remain before the viewport; assertions compare emitted backdrop and viewport ordering.
- Toast countdown pausing requires hover, focus, or a related target still inside the toast; otherwise the timer resumes.

**Section sources**
- [test-animation-browser.mjs:153-265](file://rust/tools/test-animation-browser.mjs#L153-L265)
- [skeleton.rs:18-89](file://rust/crates/front-ui/src/components/skeleton.rs#L18-L89)
- [dialog.rs:360-386](file://rust/crates/front-ui/src/components/dialog.rs#L360-L386)
- [toast.rs:48-114](file://rust/crates/front-ui/src/components/toast.rs#L48-L114)

## Conclusion
The `front-ui` library provides a cohesive Leptos component family built around strong typing, controlled state, tailwind-inspired class contracts, and careful accessibility wiring where interactivity demands it. Buttons and their specialized form of IconButton are foundational, Inputs and Selects compose shared sizing, while overlays such as Dialog, Popover, Menu, and Toast coordinate platform-level focus and visibility. Table and Tabs deliver advanced behavior through virtualization and focus algorithms. Twenty 2.61 motion parity is driven by `twenty-ui-motion` CSS layers, duration tokens, portal-mounted popups, and consistent `data-starting-style` / `data-ending-style` / `inert` lifecycles. Skeleton placeholders introduce reusable shimmer animation alongside those behaviors.

For production applications:
- Prefer controlled components for predictable state management.
- Keep visual variants aligned with semantic meaning using tones, variants, and sizes.
- Respect keyboard behaviors and ARIA attributes rather than duplicating them.
- Use shared classes and data attributes for stable styling and testing.
- Extend rather than override overlay internals; rely on overlay support where available.
- Align expectations with the generated motion layer: durations come from CSS variables, overlays use portals, and reduced motion is respected through both JS gates and upstream CSS.
- Validate props against documented enums and respect runtime assertions found in components such as Tag and SidePanel.