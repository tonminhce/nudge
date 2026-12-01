# UI Component Library

<cite>
**Referenced Files in This Document**
- [lib.rs](file://rust/crates/front-ui/src/lib.rs)
- [components.rs](file://rust/crates/front-ui/src/components.rs)
- [tokens.rs](file://rust/crates/front-ui/src/tokens.rs)
- [icons.rs](file://rust/crates/front-ui/src/icons.rs)
- [button.rs](file://rust/crates/front-ui/src/components/button.rs)
- [input.rs](file://rust/crates/front-ui/src/components/input.rs)
- [select.rs](file://rust/crates/front-ui/src/components/select.rs)
- [dialog.rs](file://rust/crates/front-ui/src/components/dialog.rs)
- [table.rs](file://rust/crates/front-ui/src/components/table.rs)
- [tabs.rs](file://rust/crates/front-ui/src/components/tabs.rs)
- [badge.rs](file://rust/crates/front-ui/src/components/badge.rs)
- [avatar.rs](file://rust/crates/front-ui/src/components/avatar.rs)
- [tooltip.rs](file://rust/crates/front-ui/src/components/tooltip.rs)
- [separator.rs](file://rust/crates/front-ui/src/components/separator.rs)
- [collapsible.rs](file://rust/crates/front-ui/src/components/collapsible.rs)
- [switch.rs](file://rust/crates/front-ui/src/components/switch.rs)
- [menu.rs](file://rust/crates/front-ui/src/components/menu.rs)
- [popover.rs](file://rust/crates/front-ui/src/components/popover.rs)
- [theme.rs](file://rust/crates/front-ui/src/components/theme.rs)
- [overlay_support.rs](file://rust/crates/front-ui/src/components/overlay_support.rs)
- [manifest.json](file://rust/crates/front-app/assets/manifest.json)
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
9. [Conclusion](#conclusion)
10. [Appendices](#appendices)

## Introduction
This document describes Nudge’s reusable Leptos UI component library under `rust/crates/front-ui`. It covers:

- Design-system foundation: CSS variables, color tokens, spacing, typography, border-radius, shadows, and animation helpers.
- Theming: light/dark mode, runtime theme switching via context, and generated CSS variable sheets.
- All UI components: Button, Input, Select, Dialog, Table, Tabs, Badge, Avatar, Tooltip, Separator, Collapsible, Switch, Menu, Popover, plus shared infrastructure.
- Icon system: generated Tabler-backed icons, custom icon types, rendering utilities, SVG attributes, and accessibility support.
- Guidelines for composition, responsive behavior through semantic tokens, and accessibility compliance verified by unit tests.
- How to extend components and create new elements without breaking upstream contracts.

The library is distributed as a Rust crate whose public surface re-exports every component module from `components.rs` and exposes the token and icon APIs from their respective modules.

**Section sources**
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Project Structure
The front-end UI crate organizes its public contract through three layers:

| Layer | Responsibility | Key Path |
|---|---|---|
| Crate root | Module declarations and upstream version constants | `src/lib.rs` |
| Public registry | Module declarations and wildcard re-exports | `src/components.rs` |
| Theme and tokens | Generated CSS values, scheme logic, and CSS generation helpers | `src/tokens.rs`, `theme/generated/*.css` |
| Icons | Generated icon metadata, renderer helper, public `Icon` Leptos component | `src/icons.rs` |
| Components | Feature-per-file Leptos components with ARIA, state, events, and CSS class contracts | `src/components/*` |

```mermaid
graph TB
  Root["crate root<br/>\"src/lib.rs\""]
  Registry["components registry<br/>\"src/components.rs\""]
  Tokens["theme + tokens<br/>\"src/tokens.rs\""]
  Icons["icon API<br/>\"src/icons.rs\""]
  Shared["shared helpers<br/>join_classes, next_dom_id"]
  CompButton["Button"]
  CompInput["Input + InputGroup"]
  CompSelect["Select"]
  CompDialog["Modal"]
  CompTable["Table"]
  CompTabs["Tabs"]
  CompBadge["Badge"]
  CompAvatar["Avatar"]
  CompTooltip["Tooltip"]
  CompMenu["Menu"]
  CompPopover["Popover"]
  CompSwitch["Switch"]
  CompCollapsible["Collapsible"]
  CompSeparator["Separator"]
  Overlay["Overlay support"]

  Root --> Registry
  Registry --> CompButton
  Registry --> CompInput
  Registry --> CompSelect
  Registry --> CompDialog
  Registry --> CompTable
  Registry --> CompTabs
  Registry --> CompBadge
  Registry --> CompAvatar
  Registry --> CompTooltip
  Registry --> CompMenu
  Registry --> CompPopover
  Registry --> CompSwitch
  Registry --> CompCollapsible
  Registry --> CompSeparator
  Root --> Tokens
  Root --> Icons
  CompButton --> Shared
  CompDialog --> Overlay
  CompPopover --> Overlay
  CompMenu --> Overlay
```

**Diagram sources**
- [lib.rs:3-8](file://rust/crates/front-ui/src/lib.rs#L3-L8)
- [components.rs:3-60](file://rust/crates/front-ui/src/components.rs#L3-L60)
- [dialog.rs:12-20](file://rust/crates/front-ui/src/components/dialog.rs#L12-L20)
- [popover.rs:180-215](file://rust/crates/front-ui/src/components/popover.rs#L180-L215)

**Section sources**
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Core Components
All Leptos components are exposed publicly through `front_ui::components::*`. The design consistently follows these patterns:

| Pattern | Meaning |
|---|---|
| Enum configuration props | Types like `ButtonVariant`, `ModalSize`, `TabOrientation` provide a closed set of valid styles or behaviors. |
| Controlled and uncontrolled forms | Many interactive components accept either `Signal<T>` state props or internal default state plus an `on_*_change` callback. |
| Semantic class naming | Visual styles are applied through consistent `t-*` classes while variant and state are expressed by `data-*` attributes. |
| Accessibility | Components emit appropriate ARIA roles, states, labels, and `aria-*` attributes, validated by test assertions. |
| Composition slots | Content-heavy components render `children`, `header`, `footer`, `start_icon`, `end_element`, or callback-based renderers. |

### Design primitives used by components
- Colors are selected through hue names and numeric steps mapped to generated CSS variables.
- Spacing uses a `--t-spacing-{step}` scale with both integer and half-step variants.
- Typography, font weights, line heights, icon sizes, modal widths, z-index, and animation durations are exposed as tokens.
- Border radius keys support both normal tokens and a squircle doubling strategy for supported browsers.

**Section sources**
- [button.rs:1-23](file://rust/crates/front-ui/src/components/button.rs#L1-L23)
- [dialog.rs:20-49](file://rust/crates/front-ui/src/components/dialog.rs#L20-L49)
- [tabs.rs:24-73](file://rust/crates/front-ui/src/components/tabs.rs#L24-L73)
- [tokens.rs:22-62](file://rust/crates/front-ui/src/tokens.rs#L22-L62)

## Architecture Overview
Nudge’s UI architecture separates appearance, interactivity, and platform concerns:

- **Tokens layer**: Pure data and helper functions that resolve CSS variable names for colors, spacing, radius, shadows, fonts, and animations.
- **Theme layer**: `ThemeState` provides the active scheme, root class, and active stylesheet; `ThemeScope` injects context and sets browser `color-scheme`.
- **Component layer**: Each feature file defines one or more Leptos components and emits semantic DOM output.
- **Overlay layer**: Modal-like behavior is centralized in overlay handling: portal mounting, scroll locking, focus trapping, Escape handling, and background restoration.

```mermaid
sequenceDiagram
  participant App as "Caller Application"
  participant ThemeScope as "ThemeScope"
  participant TokenGen as "token generator"
  participant View as "Leptos view tree"
  participant DOM as "Browser DOM"

  App->>ThemeScope: Render with Scheme
  ThemeScope->>View: Provide ThemeState
  View->>DOM: Emit \"light\" or \"dark\" root class
  App->>TokenGen: Generate or load CSS
  TokenGen-->>App: Variable table per scheme
  App->>DOM: Attach tokens-light.css or tokens-dark.css
  Note over View,DOM: Components read CSS variables and data attributes
```

**Diagram sources**
- [theme.rs:25-61](file://rust/crates/front-ui/src/components/theme.rs#L25-L61)
- [tokens.rs:66-82](file://rust/crates/front-ui/src/tokens.rs#L66-L82)

**Section sources**
- [tokens.rs:10-195](file://rust/crates/front-ui/src/tokens.rs#L10-L195)
- [theme.rs:25-61](file://rust/crates/front-ui/src/components/theme.rs#L25-L61)

## Detailed Component Analysis

### Button
`Button` is a versatile control supporting visual variants, semantic states, loading indicators, and icons.

**Configuration**
- `variant`: `Solid`, `Outline`, `Ghost`, `Soft`, `Link`.
- `color`: `Neutral`, `Accent`, `Danger`, `Success`, `Inherit`.
- `size`: `Sm`, `Md`.
- `full_width`, `loading`, `elevated`, `disabled`.
- Event: `on_click: Option<Callback<MouseEvent>>`.
- Slots: `children`, optional `start_icon`, optional `end_icon`.

**Accessibility**
- When loading is true, the button emits `aria-busy="true"`.
- Decorative icon spans use `aria-hidden="true"`.
- Loader and hidden-state spans are also marked inaccessible to assistive technology.

**Props validation**
- The combination of solid variant with inherit color is rejected because it lacks sufficient contrast definition.

```mermaid
flowchart TD
  Start(["Render Button"]) --> ResolveConfig["Resolve variant, color, size"]
  ResolveConfig --> ValidateColor{"Solid + Inherit?"}
  ValidateColor -->|Yes| Error["Return ButtonError"]
  ValidateColor -->|No| BuildClass["Build base and elevated class"]
  BuildClass --> RenderContent["Render label, start icon, end icon"]
  RenderContent --> Loading{"loading == true?"}
  Loading -->|Yes| ShowLoader["Render aria-hidden loader"]
  Loading -->|No| End(["Accessible DOM node"])
  Error --> End
```

**Diagram sources**
- [button.rs:133-169](file://rust/crates/front-ui/src/components/button.rs#L133-L169)
- [button.rs:169-235](file://rust/crates/front-ui/src/components/button.rs#L169-L235)

**Section sources**
- [button.rs:1-371](file://rust/crates/front-ui/src/components/button.rs#L1-L371)

### Input and InputGroup
`Input` renders a native HTML input with consistent sizing and variant styling, plus controlled value semantics. `InputGroup` composes leading and trailing nodes around a plain-style input.

**Key props**
- `size`: `Sm`, `Md`.
- `variant`: `Default`, `Plain`; grouped inputs automatically become `Plain`.
- `has_focus_ring`, `grouped`, `input_type`, `name`, `placeholder`, `value`, `required`, `disabled`, `class`.
- Events: `on_input`, `on_change`.

**Behavior**
- Default type is text; empty `input_type` defaults safely.
- Native attribute propagation is explicitly tested for email, name, placeholder, value, required, and disabled.
- Controlled inputs update by reading the signal and re-rendering the updated value.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Input as "Input"
  participant Callback as "on_input / on_change"
  participant View as "Parent view"

  User->>Input: Type into input
  Input->>Input: If disabled, ignore event
  Input->>Callback: Run on_input(event_target_value)
  Callback->>View: Update parent state
  View->>Input: Re-render with new value signal
  Note over Input,View: Same pattern applies to on_change
```

**Diagram sources**
- [input.rs:47-111](file://rust/crates/front-ui/src/components/input.rs#L47-L111)

**Section sources**
- [input.rs:1-227](file://rust/crates/front-ui/src/components/input.rs#L1-L227)

### Select
`Select` renders a trigger styled as an input and a popup listbox. It does not manage backend selection internally; instead, `SelectItem` represents display state, and callers control open/state externally when needed.

**Props**
- Required: `placeholder`.
- Optional: `value`, `open`, `size`, `items`, `group_label`, `class`.

**Accessibility**
- Trigger button has `aria-haspopup="listbox"` and `aria-expanded`.
- Popup container has `role="listbox"`.
- Items have `role="option"`, `aria-selected`, `data-selected`, and `data-disabled`.

```mermaid
flowchart TD
  Props["Placeholder + items + open state"] --> Trigger["Input-styled trigger"]
  Trigger --> Popup["Listbox popup"]
  Popup --> GroupLabel["Optional group label"]
  Popup --> Separator["Visual separator"]
  Separator --> Options["Option items"]
  Options --> Selected["Selected item shows value"]
  Open["open=false"] --> Hidden["Popup hidden by consumer"]
  Open --> Visible["Popup shown by consumer"]
```

**Diagram sources**
- [select.rs:9-20](file://rust/crates/front-ui/src/components/select.rs#L9-L20)
- [select.rs:51-109](file://rust/crates/front-ui/src/components/select.rs#L51-L109)

**Section sources**
- [select.rs:1-185](file://rust/crates/front-ui/src/components/select.rs#L1-L185)

### Dialog (Modal)
`Modal` is the primary overlay dialog. It manages portal placement, scroll locks, focus trapping, escape closing, backdrop presentation, title/description associations, and theme-aware viewport styling.

**Props**
- Required: `title`.
- Optional: `description`, `size`, `open`, `default_open`, `on_open_change`, `children`, `footer`, `class`.

**Supported sizes**
`Sm`, `Compact`, `Md`, `Lg`, `Xl`, `Fullscreen`; each maps to a CSS token for width or fullscreen dimensions.

**Accessibility**
- Root viewport is presentation-only; inner content dialog role has `aria-labelledby` and optionally `aria-describedby`.
- Escape key closes the modal.
- Focus is trapped inside the popup while open.
- Previous focus is restored on close.

```mermaid
sequenceDiagram
  participant Parent as "Parent component"
  participant Modal as "Modal"
  participant Overlay as "Overlay manager"
  participant Document as "Document"

  Parent->>Modal: Set open = true
  Modal->>Overlay: Push overlay id
  Modal->>Document: Lock scroll
  Modal->>Modal: Focus first element in popup
  User->>Modal: Press Escape
  Modal->>Modal: Call on_open_change(false)
  alt Controlled
    Modal-->>Parent: on_open_change(false)
  else Uncontrolled
    Modal->>Modal: Set internal open false
  end
  Modal->>Overlay: Remove overlay
  Modal->>Document: Restore focus
```

**Diagram sources**
- [dialog.rs:65-127](file://rust/crates/front-ui/src/components/dialog.rs#L65-L127)
- [dialog.rs:213-240](file://rust/crates/front-ui/src/components/dialog.rs#L213-L240)
- [dialog.rs:248-273](file://rust/crates/front-ui/src/components/dialog.rs#L248-L273)

**Section sources**
- [dialog.rs:1-260](file://rust/crates/front-ui/src/components/dialog.rs#L1-L260)

### Table
The table subsystem supports virtualized row windows, selectable rows, optional checkboxes, sortable headers, and customizable cell renderers.

**Shared constants**
- Fixed row height, minimum column width, cell margins/padding, page records, overscan pages, and slot window count.

**Data model**
- `TableColumn(key, label, width)`
- `TableRow(id, cells<Vec<Value>>)`
- `SlotWindow(first_row_index, slot_count)`

**Rendering**
- Row offsets and total height are calculated using constant row height.
- Visible rows are allocated through `allocate_row_scroll` and overscan buffering.
- `TableDataRow` accepts optional `render_cell` for complex cell types.
- Checkbox and selectability are optional and keyboard-safe.

```mermaid
flowchart TD
  Scroll["Scroll offset"] --> WindowIndex["Compute scrolled row index"]
  WindowIndex --> Buffer["Subtract overscan buffer"]
  Buffer --> First["Clamp to last possible row"]
  First --> Count["Compute visible slot count"]
  Count --> RenderRows["Render only visible + overscan rows"]
  RenderRows --> Efficient["Lower DOM cost than full table"]
```

**Diagram sources**
- [table.rs:11-38](file://rust/crates/front-ui/src/components/table.rs#L11-L38)
- [table.rs:54-71](file://rust/crates/front-ui/src/components/table.rs#L54-L71)

**Section sources**
- [table.rs:1-260](file://rust/crates/front-ui/src/components/table.rs#L1-L260)

### Tabs
`Tabs` is a multi-element controller composed of `Tabs`, `TabList`, tab buttons, and `TabPanel`. It supports horizontal or vertical orientation, controlled or uncontrolled selection, keeping panels mounted, and ARIA tab roles.

**Configuration**
- Size: `Compact`, `Sm`, `Md`.
- Variant: `Plain`, `Filled`.
- Orientation: `Horizontal`, `Vertical`.
- Item definition: `TabItem(value, label, disabled)`.

**Accessibility**
- Tab buttons have `role="tab"`, `aria-selected`, `aria-controls`, and `aria-disabled`.
- Tab list announces orientation via `aria-orientation`.
- Panels have `role="tabpanel"` and are linked through `aria-labelledby`.
- Keyboard navigation routes arrow/Home/End keys to enabled tabs in the correct axis direction.

**Section sources**
- [tabs.rs:1-200](file://rust/crates/front-ui/src/components/tabs.rs#L1-L200)

### Badge
`Badge` renders a lightweight status indicator supporting tone, variant, and size.

**Props**
- Optional `label` or `children`.
- `tone`: `Neutral`, `Accent`, `Success`, `Warning`, `Danger`.
- `variant`: `Solid`, `Outline`, `Soft`.
- `size`: `Sm`, `Md`.

It delegates presentation entirely to CSS attributes and a root `t-badge` class, so styling remains configurable.

**Section sources**
- [badge.rs:1-147](file://rust/crates/front-ui/src/components/badge.rs#L1-L147)

### Avatar
`Avatar` renders an image fallback, initial-letter fallback, deterministic theme color, shape, size, soft or outline variant, pulsing indicator, and ring.

**Important APIs**
- `get_avatar_initial(name: &str) -> String`: derives first uppercase character.
- `string_to_theme_color(string: &str) -> &'static str`: selects a hue deterministically from the name.
- `string_to_theme_color_p3(string: &str, variant: u8, scheme: Scheme) -> Option<&'static str>`: resolves a P3 color token for the current scheme.

**Props**
- Optional `name`, `size`, `shape`, `variant`, `image_url`, `pulsing`, `ring`, `class`.

**Design note**
- Background, text, and border hue/step variables are computed from the name and variant to produce consistent identity visuals.

**Section sources**
- [avatar.rs:1-160](file://rust/crates/front-ui/src/components/avatar.rs#L1-L160)

### Tooltip
`Tooltip` renders a positioned bubble containing an optional icon, title, and description, with `content` as fallback label.

**Props**
- Required: `content`.
- Optional: `title`, `description`, `icon`, `side`, `open`, `class`.

**Styling contract**
- Uses `--t-tooltip-background` and `--t-tooltip-color` directly.
- Positioner uses `data-side` to communicate orientation to CSS.

**Section sources**
- [tooltip.rs:1-126](file://rust/crates/front-ui/src/components/tooltip.rs#L1-L126)

### Separator, Collapsible, Switch
These atomic layout and form components follow shared conventions.

| Component | Purpose | Key attributes |
|---|---|---|
| `Separator` | Decorative or semantic divider | `orientation`, `decorative`, `role="separator"`, `aria-orientation`, `aria-hidden` |
| `Collapsible` | Toggleable content region | `trigger`, `content`, `open` signal, `on_open_change`, `aria-expanded`, `aria-controls`, `role="region"`, `aria-labelledby` |
| `Switch` | Boolean toggle | `checked`, `on_change`, `label`, `role="switch"`, `aria-checked`, `aria-label` |

**Section sources**
- [separator.rs:1-83](file://rust/crates/front-ui/src/components/separator.rs#L1-L83)
- [collapsible.rs:1-144](file://rust/crates/front-ui/src/components/collapsible.rs#L1-L144)
- [switch.rs:1-99](file://rust/crates/front-ui/src/components/switch.rs#L1-L99)

### Menu and Popover
Both are advanced overlay widgets built on shared overlay infrastructure.

#### Menu
- Renders selectable items through ARIA menu roles.
- Supports optional selected/radio mode via item scanning.
- Handles external click-outside and focus-outside closure.
- Emits `on_select`, optional `on_close`, optional header and group label.

#### Popover
- Wraps any trigger and child content.
- Computes positioning relative to the trigger.
- Provides `escape` and outside-click-close behavior.
- Exposes `id`, placement, controlled/open state, and focus restoration.

```mermaid
classDiagram
  class OverlayManager {
    +push_overlay(id)
    +remove_overlay(id)
    +is_top_overlay(id) bool
    +acquire_scroll_lock()
    +release_scroll_lock()
    +restore_focus(element)
  }

  class Popover {
    +trigger AnyView
    +content ChildrenFn
    +open Signal<bool>
    +placement
    +position_popover(trigger, content, placement)
  }

  class Modal {
    +title TextProp
    +description string
    +size ModalSize
    +trap_focus(event, popup)
  }

  class Menu {
    +items Vec<MenuItemDef>
    +focused_index usize
    +on_select(label)
  }

  Popover --> OverlayManager : "uses"
  Modal --> OverlayManager : "uses"
  Menu --> OverlayManager : "uses"
```

**Diagram sources**
- [popover.rs:188-260](file://rust/crates/front-ui/src/components/popover.rs#L188-L260)
- [dialog.rs:12-20](file://rust/crates/front-ui/src/components/dialog.rs#L12-L20)
- [menu.rs:152-186](file://rust/crates/front-ui/src/components/menu.rs#L152-L186)

**Section sources**
- [menu.rs:152-374](file://rust/crates/front-ui/src/components/menu.rs#L152-L374)
- [popover.rs:187-409](file://rust/crates/front-ui/src/components/popover.rs#L187-L409)

## Dependency Analysis
The following diagram shows major intra-crate dependencies between component modules:

```mermaid
graph LR
  Tokens["tokens.rs"]
  Icons["icons.rs"]
  Overlay["overlay_support.rs"]
  Button["components/button.rs"]
  Input["components/input.rs"]
  Select["components/select.rs"]
  Modal["components/dialog.rs"]
  Table["components/table.rs"]
  Tabs["components/tabs.rs"]
  Badge["components/badge.rs"]
  Avatar["components/avatar.rs"]
  Tooltip["components/tooltip.rs"]
  Menu["components/menu.rs"]
  Popover["components/popover.rs"]
  Switch["components/switch.rs"]
  Collapsible["components/collapsible.rs"]
  Separator["components/separator.rs"]

  Input --> Button
  Select --> Input
  Select --> Button
  Modal --> Overlay
  Modal --> Tokens
  Modal --> Button
  Table --> Overlay
  Table --> Button
  Tabs --> Overlay
  Tabs --> Button
  Avatar --> Tokens
  Avatar --> Button
  Tooltip --> Button
  Menu --> Overlay
  Menu --> Icons
  Menu --> Button
  Popover --> Overlay
  Popover --> Button
  Switch --> Button
  Collapsible --> Button
  Separator --> Button
```

**Diagram sources**
- [input.rs:1-6](file://rust/crates/front-ui/src/components/input.rs#L1-L6)
- [select.rs:1-5](file://rust/crates/front-ui/src/components/select.rs#L1-L5)
- [dialog.rs:12-20](file://rust/crates/front-ui/src/components/dialog.rs#L12-L20)
- [table.rs:1-8](file://rust/crates/front-ui/src/components/table.rs#L1-L8)
- [tabs.rs:1-14](file://rust/crates/front-ui/src/components/tabs.rs#L1-L14)
- [avatar.rs:1-5](file://rust/crates/front-ui/src/components/avatar.rs#L1-L5)
- [menu.rs:152-186](file://rust/crates/front-ui/src/components/menu.rs#L152-L186)
- [popover.rs:187-215](file://rust/crates/front-ui/src/components/popover.rs#L187-L215)

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)

## Performance Considerations

### Table virtualization
- Rows are rendered within a fixed-size row window rather than all records at once.
- Overscanning buffers rendered rows around the visible window to reduce scroll flicker.
- Constant `ROW_HEIGHT` allows fast row-to-scroll calculations.
- Cell rendering can be customized via a callback to avoid expensive transforms when static strings are sufficient.

Recommendations:
- Keep `render_cell` callbacks short and memoize derived values where possible.
- Avoid changing column definitions frequently; this forces remeasurement.
- Use the computed `total_content_height` and `row_offset_y` helpers consistently when building composite tables.

### Icon rendering and accessibility
- The generic `Icon` component computes stroke width, view box, CSS class, and style once per render.
- Custom SVG content is injected safely through `inner_html`.
- Using `aria-hidden` on decorative icons prevents redundant announcements.

### Theme switching overhead
- Theme scope only toggles a root class and a single inline style.
- Actual color changes come from swapping or authoring `tokens-light.css` and `tokens-dark.css`.
- Keep generated sheet boundaries stable to minimize DOM churn.

**Section sources**
- [table.rs:11-71](file://rust/crates/front-ui/src/components/table.rs#L11-L71)
- [icons.rs:92-146](file://rust/crates/front-ui/src/icons.rs#L92-L146)

## Troubleshooting Guide

### Theme not applying
- Ensure a `ThemeScope` component wraps your application and supplies a `Scheme`.
- Verify that the root element receives either the `light` or `dark` class.
- Confirm that the corresponding `tokens-light.css` or `tokens-dark.css` stylesheet is loaded.

**Section sources**
- [theme.rs:25-61](file://rust/crates/front-ui/src/components/theme.rs#L25-L61)
- [tokens.rs:128-195](file://rust/crates/front-ui/src/tokens.rs#L128-L195)

### Modal opens but cannot be focused
- Check whether the popup reference was resolved before attempting focus.
- Make sure no parent is setting `aria-hidden="true"` on the modal container.
- Verify that Escape handling did not cancel entry prematurely.

**Section sources**
- [dialog.rs:127-196](file://rust/crates/front-ui/src/components/dialog.rs#L127-L196)
- [overlay_support.rs:283-304](file://rust/crates/front-ui/src/components/overlay_support.rs#L283-L304)

### Select does not reflect selection
- Remember that `Select` displays items but does not automatically update an app-controlled value field unless you do so in response to interaction.
- Confirm that item `selected` reflects the current choice and that trigger `value` displays the expected label.

**Section sources**
- [select.rs:51-109](file://rust/crates/front-ui/src/components/select.rs#L51-L109)

### Button still clickable while loading
- Pass `loading=true` in addition to disabling user interaction if required by your domain.
- Inspect emitted `aria-busy` to verify that assistive technologies receive loading state.

**Section sources**
- [button.rs:217-235](file://rust/crates/front-ui/src/components/button.rs#L217-L235)

### Icon not found
- `icon_def` searches a normalized key and falls back to a known definition if lookup fails.
- Custom names can be provided through the custom icon module included at compile time.

**Section sources**
- [icons.rs:1-12](file://rust/crates/front-ui/src/icons.rs#L1-L12)
- [icons.rs:34-74](file://rust/crates/front-ui/src/icons.rs#L34-L74)

## Conclusion
Nudge’s `front-ui` crate provides a tightly integrated design system and component library for Leptos applications. Its separation of token definitions, theme context, reusable component contracts, and overlay behavior makes it predictable to extend while preserving semantic structure, accessibility, and visual consistency.

Use tokens rather than hard-coded colors, compose components through children and callback slots, rely on generated icon metadata, and keep overlays scoped through the existing overlay management layer. This approach keeps UI code readable, testable, and compatible with upstream contracts.

## Appendices

### A. Theme and Token Reference

| Category | Example Tokens or Helpers | Notes |
|---|---|---|
| Color | `--t-color-{hue}{step}`, `color(scheme, hue, step)` | Hue names include red, blue, green, purple, gray, etc. |
| Spacing | `--t-spacing-{0..32}`, `--t-spacing-{0_5,1_5}` | Integer and half-step units. |
| Radius | `--t-border-radius-{xs..xxl,pill,rounded,...}` | Some radii double under squircle support. |
| Shadows | `--t-box-shadow-{name}` | Accessible through `shadow(scheme, name)`. |
| Font | `--t-font-{name}` and `--t-font-size-{step}` | Name/path and size scale are separated. |
| Animation | `--t-animation-duration-{instant,fast,normal,slow}` | Duration tokens consumed by components. |
| Layout | Layout tokens from generated `LAYOUT_TOKENS` | Includes modal widths, tooltip colors, spacing multiplier, z-index. |

**Section sources**
- [tokens.rs:10-195](file://rust/crates/front-ui/src/tokens.rs#L10-L195)
- [tokens-light.css:1-80](file://rust/crates/front-ui/theme/generated/tokens-light.css#L1-L80)
- [tokens-dark.css:1-80](file://rust/crates/front-ui/theme/generated/tokens-dark.css#L1-L80)

### B. Icon System Reference

| Aspect | Description |
|---|---|
| Source format | Generated metadata backed by Tabler-compatible SVG names. |
| Lookup normalization | `IconNameStyle` and normalized search allow `CamelCase` and kebab-normalized names. |
| Rendering | Generic `Icon` component produces `<svg>` with consistent stroke-linecap/join. |
| Stroke scale | `IconStroke.Sm`, `Mg`, `Lg` map to explicit stroke widths. |
| Object mapping | `object_icon` maps domain objects such as person, company, opportunity, task, note, view, workflow, agent to stable Tabler icons. |
| Custom icons | Custom module is included, allowing additional icon definitions at build time. |
| Accessibility | `aria-label` can be supplied; `aria-hidden` can be forced; decorative icons carry `data-twenty-icon`. |

**Section sources**
- [icons.rs:1-200](file://rust/crates/front-ui/src/icons.rs#L1-L200)

### C. Composing and Extending Guidelines

1. Prefer enum configuration props for discrete options such as size, variant, tone, color, orientation, and placement.
2. Support controlled components by accepting a signal plus an optional change callback.
3. Delegate visual differences to CSS classes and `data-*` attributes rather than inline styles whenever possible.
4. Keep overlay interactions isolated in overlay-support-style helpers: focus management, Escape handling, outside listeners, and background restoration.
5. Add new icons through the custom icon path and use the unified `Icon` API so all consumers share stroke, size, and accessibility behavior.
6. Validate component contracts with tests asserting emitted classes, attributes, ARIA roles, and signal-driven outputs.
7. Extend existing components by wrapping them or composing multiple primitive components rather than rewriting core behavior.

[No sources needed since this section synthesizes cross-component guidelines]

### D. Application Manifest Integration
The host application manifest declares the Nudge brand, installation profile, theme color, and app icons, which sit beside the UI component library in the same front-end build.

**Section sources**
- [manifest.json:1-54](file://rust/crates/front-app/assets/manifest.json#L1-L54)