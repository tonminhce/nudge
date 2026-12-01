# Feedback & Status Components

<cite>
**Referenced Files in This Document**
- [toast.rs](file://rust/crates/front-ui/src/components/toast.rs)
- [badge.rs](file://rust/crates/front-ui/src/components/badge.rs)
- [tag.rs](file://rust/crates/front-ui/src/components/tag.rs)
- [chip.rs](file://rust/crates/front-ui/src/components/chip.rs)
- [avatar.rs](file://rust/crates/front-ui/src/components/avatar.rs)
- [icon_button.rs](file://rust/crates/front-ui/src/components/icon_button.rs)
- [primitives.css](file://rust/crates/front-app/assets/primitives.css)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Shared Overlay and Popover Styling](#shared-overlay-and-popover-styling)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Accessibility Guide](#accessibility-guide)
10. [Responsive Design Considerations](#responsive-design-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction
This document explains the feedback and status display components used by the Leptos-based front-end application: **Toast**, **Badge**, **Tag**, **Chip**, **Avatar**, and **IconButton**. These components provide notifications, lightweight indicators, labeled chips, identity placeholders, and icon-only action controls.

The documentation covers:
- Prop and attribute APIs for content, styling, positioning, and lifecycle control.
- Leptos usage examples that demonstrate real-world patterns.
- Animation states, auto-dismissal behavior, stacking strategies, and responsive design.
- Accessibility features such as ARIA labels, roles, `aria-live` regions, focus handling, and screen reader announcements.
- Shared popover, menu, dialog, tab, and select overlay corner shape and radius rendering governed by shared CSS.

No component implementation code is reproduced here; instead, source references identify where each feature is defined.

## Project Structure
The components live under the shared UI crate:

```mermaid
graph TB
  subgraph "UI Crate"
    T["toast.rs"]
    B["badge.rs"]
    G["tag.rs"]
    C["chip.rs"]
    A["avatar.rs"]
    I["icon_button.rs"]
  end
  App["Frontend app"] --> T
  App --> B
  App --> G
  App --> C
  App --> A
  App --> I
  Styles["primitives.css<br/>Overlay corner shapes"] --> T
  Styles --> B
  Styles --> G
  Styles --> C
  Styles --> A
  Styles --> I
```

**Diagram sources**
- [toast.rs:1-40](file://rust/crates/front-ui/src/components/toast.rs#L1-L40)
- [badge.rs:1-30](file://rust/crates/front-ui/src/components/badge.rs#L1-L30)
- [tag.rs:1-30](file://rust/crates/front-ui/src/components/tag.rs#L1-L30)
- [chip.rs:1-30](file://rust/crates/front-ui/src/components/chip.rs#L1-L30)
- [avatar.rs:1-30](file://rust/crates/front-ui/src/components/avatar.rs#L1-L30)
- [icon_button.rs:1-30](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L30)
- [primitives.css:1-L587](file://rust/crates/front-app/assets/primitives.css#L1-L587)

Each file exports a Leptos `#[component]`, public enums or constants, and CSS class names that style rendering through data attributes and CSS variables.

**Section sources**
- [toast.rs:1-40](file://rust/crates/front-ui/src/components/toast.rs#L1-L40)
- [badge.rs:1-30](file://rust/crates/front-ui/src/components/badge.rs#L1-L30)
- [tag.rs:1-30](file://rust/crates/front-ui/src/components/tag.rs#L1-L30)
- [chip.rs:1-30](file://rust/crates/front-ui/src/components/chip.rs#L1-L30)
- [avatar.rs:1-30](file://rust/crates/front-ui/src/components/avatar.rs#L1-L30)
- [icon_button.rs:1-30](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L30)

## Core Components
| Component | Purpose | Key Styling Controls | Lifecycle & Behavior | Accessibility Highlights |
|---|---|---|---|---|
| Toast | Notifications and status messages, optionally with dismiss actions | Tone, duration, custom class | Optional automatic dismissal via callback; animation frame triggers fade/slide-in | `role="status"` or `"alert"`, `aria-live="polite"`, close button label |
| Badge | Small non-interactive status labels | Tone, variant, size, custom class | Purely presentational | None intrinsic; often paired with other controls |
| Tag | Labeled tag with optional icon and overflow truncation | Color, variant, weight, border style, truncation | Presentational | Start icon container is `aria-hidden="true"` |
| Chip | Interactive-looking chip containing text and optional start/end elements | Variant, shape, size, color, weight, truncation, clickable marker | Presentational wrapper around a div; interactivity left to consumers | No native focus semantics unless wrapped by another element |
| Avatar | Image placeholder with seeded initials | Size, shape, variant, pulsing, ring, custom class | Resolves deterministic theme color from name | Fallback initial span is `aria-hidden="true"` |
| IconButton | Icon-focused button supporting tooltip and loading state | Size, shape, variant, color, disabled, loading | Loading sets `disabled`; tooltip wraps anchor for labeling | Button has `type="button"`, icon span is `aria-hidden="true"`; tooltip provides label context |

**Section sources**
- [toast.rs:12-123](file://rust/crates/front-ui/src/components/toast.rs#L12-L123)
- [badge.rs:56-104](file://rust/crates/front-ui/src/components/badge.rs#L56-L104)
- [tag.rs:78-146](file://rust/crates/front-ui/src/components/tag.rs#L78-L146)
- [chip.rs:85-151](file://rust/crates/front-ui/src/components/chip.rs#L85-L151)
- [avatar.rs:119-176](file://rust/crates/front-ui/src/components/avatar.rs#L119-L176)
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)

## Architecture Overview
Feedback components follow a consistent pattern:
1. Props are consumed as Leptos props.
2. Enum variants are serialized into `data-*` attributes.
3. Layout and appearance are driven by CSS classes and CSS variables.
4. Interaction is either presentational or delegated (for example, IconButton wraps user content; Toast exposes an `on_dismiss` callback).

```mermaid
graph TB
  ViewState["Parent State<br/>Records, Settings, Pages"] --> Dispatcher["Show/Hide Notification Logic"]
  Dispatcher --> Viewport["ToastViewport region"]
  Viewport --> Items["Rendered Toast items"]
  Items --> Dismiss["Auto-dismiss timer"]
  Dismiss --> Callback["on_dismiss callback"]

  Presenter["List/Table/Card"] --> Badges["Badges, Tags, Chips"]
  Presenter --> Avatars["Avatars"]
  Presenter --> Controls["IconButton controls"]

  OverlayStyles["Shared overlays<br/>Popover, Menu, Select, Tabs"] --> Badges
  OverlayStyles --> Controls
```

**Diagram sources**
- [toast.rs:84-123](file://rust/crates/front-ui/src/components/toast.rs#L84-L123)
- [toast.rs:201-354](file://rust/crates/front-ui/src/components/toast.rs#L201-L354)
- [badge.rs:56-104](file://rust/crates/front-ui/src/components/badge.rs#L56-L104)
- [tag.rs:78-146](file://rust/crates/front-ui/src/components/tag.rs#L78-L146)
- [chip.rs:85-151](file://rust/crates/front-ui/src/components/chip.rs#L85-L151)
- [avatar.rs:119-176](file://rust/crates/front-ui/src/components/avatar.rs#L119-L176)
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)
- [primitives.css:1-L587](file://rust/crates/front-app/assets/primitives.css#L1-L587)

## Detailed Component Analysis

### Toast
Toast displays contextual feedback at the edge of the viewport. It supports different tones, titles, descriptions, custom body content, auto-dismissal, and progress countdowns.

#### API Summary
- `Toast`:
  - `title: String` – Required message title.
  - `description: Option<&'static str>` – Optional secondary message.
  - `children: Option<Children>` – Custom body area rendered below the title/description.
  - `tone: Option<ToastTone>` – Visual and semantic tone.
  - `on_dismiss: Option<Callback<()>>` – Invoked when the toast should be removed.
  - `duration: Option<u32>` – Auto-dismiss milliseconds; when provided together with `on_dismiss`, a timer runs after which the callback executes.
  - `class: &'static str` – Additional root class.
- `ToastViewport`:
  - Accepts children slots for toast instances.
  - Adds a globally positioned notification region with ARIA role and label.

#### Styling and Presentation
- Root class uses `t-toast`.
- Each item applies `t-toast-item` and `t-toast-item-content`.
- Header, icon, title, description, body, actions, and dismiss button all use dedicated class constants.
- Tone drives color-related CSS variables for the progress bar and icon.
- Countdown width and duration are computed from `duration`.

#### Animation and Lifecycle
- On the web target, the toast item performs an animated enter using a browser animation helper. The animation updates row height, opacity, and transform over a fixed duration and easing.
- Automatic dismissal only starts when both `duration` and `on_dismiss` are set; it schedules a local async task that invokes the callback after `duration` milliseconds.
- Default tone is info, default duration for the visual countdown is approximately six seconds.

```mermaid
sequenceDiagram
  participant Caller as "Caller Component"
  participant Viewport as "ToastViewport"
  participant Item as "Toast"
  participant Timer as "Async Timer"
  participant Dismiss as "on_dismiss Callback"

  Caller->>Viewport: Add <Toast /> node
  Viewport-->>Item: Render toast DOM
  Item->>Item: Resolve tone and content
  Item->>Item: Compute countdown properties
  alt duration and on_dismiss both provided
    Item->>Timer: Schedule callback(duration)
    Timer-->>Dismiss: Invoke on_dismiss()
    Dismiss->>Caller: Remove toast from state
  else no auto-dismiss
    Item-->>Caller: Manual interaction via close button
  end
```

**Diagram sources**
- [toast.rs:84-123](file://rust/crates/front-ui/src/components/toast.rs#L84-L123)
- [toast.rs:201-354](file://rust/crates/front-ui/src/components/toast.rs#L201-L354)

#### Practical Usage Patterns
- **Simple success notification**: Provide `title`, optional `tone`, and an `on_dismiss` handler to update local state.
- **Alert-style error toast**: Use the error tone; the role switches to alert so assistive technologies may prioritize it.
- **Rich toast body**: Pass `children` to include extra instructions while still showing title and description.
- **Configured stack position**: Place multiple toasts inside a single `ToastViewport`; its `z-index` and region attributes define common layout infrastructure.

#### Stacking Strategy Notes
- The toast viewport adds a high `z-index` and uses an explicit left-to-right direction.
- Per-item animations animate grid template rows, which can help nested list layout expand gracefully. Consumers are responsible for ensuring a parent container positions and stacks items appropriately because this file does not define its own flex/grid stack layout directly beyond class names and viewport role.
- For multiple concurrent toasts, render several `Toast` nodes inside one `ToastViewport` and drive their visibility through component-level state.

**Section sources**
- [toast.rs:12-83](file://rust/crates/front-ui/src/components/toast.rs#L12-L83)
- [toast.rs:84-123](file://rust/crates/front-ui/src/components/toast.rs#L84-L123)
- [toast.rs:201-354](file://rust/crates/front-ui/src/components/toast.rs#L201-L354)

### Badge
A badge presents compact textual status information without inherent interactivity.

#### API Summary
- `Badge`:
  - `label: Option<&'static str>` – When children are absent, this text is rendered.
  - `children: Option<Children>` – Allows arbitrary markup to replace or extend the label.
  - `tone: Option<BadgeTone>` – Neutral, Accent, Success, Warning, Danger.
  - `variant: Option<BadgeVariant>` – Solid, Outline, Soft.
  - `size: Option<BadgeSize>` – Small or Medium.
  - `class: &'static str` – Additional root class.

#### Presentation Model
- Renders a `<span>` with classes and data attributes: `data-tone`, `data-variant`, `data-size`.
- Defaults to neutral tone, soft variant, medium size.

```mermaid
flowchart TD
  Start(["Props received"]) --> Defaults["Apply default tone/variant/size"]
  Defaults --> Content{"Has children?"}
  Content -->|Yes| ChildrenPath["Use children"]
  Content -->|No| LabelPath["Use label"]
  ChildrenPath --> Render["Render span with data attributes"]
  LabelPath --> Render
  Render --> End(["Presentational badge"])
```

**Diagram sources**
- [badge.rs:56-104](file://rust/crates/front-ui/src/components/badge.rs#L56-L104)

#### Practical Usage Patterns
- Use a success badge next to record status text.
- Wrap interactive content in the badge’s child slot when pairing with external toggles.
- Customize the outer class for contextual overrides.

**Section sources**
- [badge.rs:5-55](file://rust/crates/front-ui/src/components/badge.rs#L5-L55)
- [badge.rs:56-104](file://rust/crates/front-ui/src/components/badge.rs#L56-L104)

### Tag
A tag emphasizes labeled metadata, with support for icons, colors, variants, weights, border styles, and overflow truncation.

#### API Summary
- `Tag`:
  - `children: Children` – Required text content.
  - `color: Option<&'static str>` – Theme hue or transparent; validated against allowed hues.
  - `variant: Option<TagVariant>` – Soft, Outline, Ghost, Solid.
  - `weight: Option<TagWeight>` – Regular or Medium.
  - `border_style: Option<TagBorderStyle>` – Solid, Dashed, Dotted.
  - `start_icon: Option<AnyView>` – Optional leading icon.
  - `truncate: bool` – Enables truncation behavior via a boolean data attribute.
  - `class: &'static str` – Additional root class.

#### Validation and Colors
- If `color` is empty, defaults to gray.
- Asserts that every supplied color is either the special transparent value or one of the predefined theme hues.
- Uses CSS variables for background, text color, and border style depending on the color.

```mermaid
flowchart TD
  Start(["Tag created"]) --> NormalizeColor["Normalize color<br/>default to gray"]
  NormalizeColor --> ValidateColor{"Valid hue or transparent?"}
  ValidateColor -->|No| Error["Assert unknown color"]
  ValidateColor -->|Yes| ComputeStyles["Compute CSS variables<br/>background, text, border-style"]
  ComputeStyles --> RenderDom["Render span with content and data attributes"]
```

**Diagram sources**
- [tag.rs:78-146](file://rust/crates/front-ui/src/components/tag.rs#L78-L146)

#### Practical Usage Patterns
- Show entity categories, statuses, or system-defined tags.
- Use transparent color to blend into existing surfaces.
- Truncate long labels in dense tables or lists.

**Section sources**
- [tag.rs:5-77](file://rust/crates/front-ui/src/components/tag.rs#L5-L77)
- [tag.rs:78-146](file://rust/crates/front-ui/src/components/tag.rs#L78-L146)

### Chip
A chip is a flexible container for small content blocks, often used as filters or selections. It exposes many presentation data attributes but does not add button semantics itself.

#### API Summary
- `Chip`:
  - `children: Children` – Main label.
  - `variant: Option<ChipVariant>` – Solid, Soft, Ghost, Plain, Outline.
  - `shape: Option<ChipShape>` – Square or Round.
  - `size: Option<ChipSize>` – Small or Medium.
  - `color: Option<ChipColor>` – Primary or Secondary.
  - `weight: Option<ChipWeight>` – Regular or Medium.
  - `start_element: Option<AnyView>` – Leading visual chunk.
  - `end_element: Option<AnyView>` – Trailing visual chunk.
  - `end_element_divider: bool` – Inserts a divider before the end element.
  - `truncate: bool` – Enables truncation via a boolean data attribute.
  - `clickable: bool` – Exposes click-oriented styling intent via a boolean data attribute.
  - `class: &'static str` – Additional root class.

#### Presentation Model
- Renders a `<div>` with classes and data attributes reflecting variant, shape, size, color, weight, truncation, and clickable state.
- Always includes a label span wrapping the main children.

```mermaid
flowchart TD
  Start(["Chip props"]) --> Defaults["Resolve enum defaults"]
  Defaults --> BuildClasses["Combine root class and custom class"]
  BuildClasses --> Slots{"Start or end elements?"}
  Slots -->|Any| Assemble["Assemble label with optional start, divider, end"]
  Slots -->|None| LabelOnly["Render label span"]
  Assemble --> Emit["Emit div with data-* attributes"]
  LabelOnly --> Emit
```

**Diagram sources**
- [chip.rs:85-151](file://rust/crates/front-ui/src/components/chip.rs#L85-L151)

#### Practical Usage Patterns
- Pair with local or global selection state if chips are part of multi-select interfaces.
- Use `end_element_divider=true` to create segmented filter chips.
- Keep chips readable by enabling truncation for lengthy labels.

**Section sources**
- [chip.rs:5-84](file://rust/crates/front-ui/src/components/chip.rs#L5-L84)
- [chip.rs:85-151](file://rust/crates/front-ui/src/components/chip.rs#L85-L151)

### Avatar
An avatar renders an image with a fallback initial and a deterministic theme color derived from a name string.

#### API Summary
- `Avatar`:
  - `name: Option<&'static str>` – Used for initials and color seeding.
  - `size: Option<AvatarSize>` – Xxs, Xs, Sm, Md, Lg, Xl, Xxl.
  - `shape: Option<AvatarShape>` – Square, RoundedSquare, Circle.
  - `variant: Option<AvatarVariant>` – Soft or Outline.
  - `image_url: Option<&'static str>` – Optional image source; empty means fallback-only rendering.
  - `pulsing: bool` – Enables a pulsing indicator state.
  - `ring: bool` – Shows a ring-style visual state.
  - `class: &'static str` – Additional root class.

#### Initials and Seeded Color
- Extracts the first uppercase character from the trimmed name.
- Hashes the name to pick a stable hue from the theme palette.
- Computes CSS variable values for text color, background color, and optional outline border.
- When `variant=Outline`, computes a visible border.

```mermaid
flowchart TD
  Start(["Avatar input"]) --> Init["Compute first uppercase initial"]
  Init --> SeedHash["Hash name to select theme hue"]
  SeedHash --> ComputeVars["Compute CSS variables<br/>color, background, border"]
  ComputeVars --> HasImage{"image_url provided?"}
  HasImage -->|Yes| WithImg["Render img then fallback initial"]
  HasImage -->|No| FallbackOnly["Render only fallback initial"]
  WithImg --> Done(["Avatar with controlled sizing and styling"])
  FallbackOnly --> Done
```

**Diagram sources**
- [avatar.rs:41-118](file://rust/crates/front-ui/src/components/avatar.rs#L41-L118)
- [avatar.rs:119-176](file://rust/crates/front-ui/src/components/avatar.rs#L119-L176)

#### Practical Usage Patterns
- Use with user records where an uploaded image may be absent.
- Set `ring=true` or `pulsing=true` to indicate online or active states when styled accordingly elsewhere.
- Change shape and size to fit avatars in tables, menus, and headers.

**Section sources**
- [avatar.rs:5-40](file://rust/crates/front-ui/src/components/avatar.rs#L5-L40)
- [avatar.rs:41-118](file://rust/crates/front-ui/src/components/avatar.rs#L41-L118)
- [avatar.rs:119-176](file://rust/crates/front-ui/src/components/avatar.rs#L119-L176)

### IconButton
An icon-centered button that inherits most styling from the base button component but adds icon-specific sizing, shape, loading, and tooltip anchoring.

#### API Summary
- `IconButton`:
  - `children: Children` – Required icon element.
  - `size: Option<IconButtonSize>` – Xs, Sm, Md; maps to resolved button sizes xs/sm and md.
  - `shape: Option<IconButtonShape>` – Square or Round.
  - `variant: Option<ButtonVariant>` – Inherited from the base button; defaults to ghost.
  - `color: Option<ButtonColor>` – Inherited from the base button; defaults to neutral.
  - `disabled: bool` – Marks the button disabled.
  - `loading: bool` – Sets `data-loading` and disables the button.
  - `tooltip: Option<&'static str>` – Wraps the button in a tooltip anchor that carries the tooltip and an `aria-label`.
  - `class: &'static str` – Additional root class.

#### Behavior
- The actual button always uses `type="button"`.
- The inner icon span is marked `aria-hidden="true"` because meaningful labeling comes from the button itself or the tooltip anchor.
- If a tooltip is provided, the button is wrapped in a span with `data-tooltip` and an accessible label.
- `loading=true` is equivalent to `effective_disabled=true`.

```mermaid
sequenceDiagram
  participant Parent as "Consumer"
  participant Button as "IconButton"
  participant Anchor as "Tooltip Anchor"
  participant ScreenReader as "Assistive Technology"

  Parent->>Button: Render with icon, options, optional tooltip
  alt tooltip present
    Button->>Anchor: Wrap button and set data-tooltip + aria-label
    Anchor-->>ScreenReader: Announce tooltip label
  else no tooltip
    Button-->>ScreenReader: Use button semantics
  end
  Button->>Button: Map size to button size
  Button->>Button: Combine inherited button classes and icon-specific classes
```

**Diagram sources**
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)

#### Practical Usage Patterns
- Use delete, edit, copy, or menu-trigger actions where space is constrained.
- Show `loading=true` during asynchronous operations; the button becomes disabled until the operation completes.
- Always ensure the icon conveys meaning, either because it is conventionally understood or because a tooltip/screen-reader label clarifies its purpose.

**Section sources**
- [icon_button.rs:5-68](file://rust/crates/front-ui/src/components/icon_button.rs#L5-L68)
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)

## Shared Overlay and Popover Styling
These components commonly appear alongside shared overlay primitives such as popovers, menus, selects, dialogs, and tabs. Their rounding behavior is currently governed by `primitives.css`.

### Corner Shape and Radius Mapping
When the browser supports `corner-shape: squircle`, shared containers including `.t-dialog-popup`, `.t-popover-content`, `.t-select-popup`, `.t-menu-root`, and `.t-tabs-content` apply `border-radius` alongside `corner-shape: var(--t-corner-shape, superellipse(2.2))`. This makes those floating containers share a uniform corner model rather than relying solely on static CSS border radius.

```mermaid
flowchart LR
  Browser["Browser supports corner-shape: squircle?"] -->|Yes| Squircle[".t-dialog-popup / .t-popover-content<br/>.t-select-popup / .t-menu-root / .t-tabs-content<br/>apply superellipse(2.2) and border-radius"]
  Browser -->|No| Standard["Fallback to regular border-radius behavior"]
```

**Diagram sources**
- [primitives.css:500-L587](file://rust/crates/front-app/assets/primitives.css#L500-L587)

### Menu Item Styling
Menu entries use:
- Border radius `12px`.
- Vertical height minimum `32px`.
- Horizontal padding `0 4px`.
- Secondary text color via `var(--t-font-color-secondary)` when not highlighted.
- Highlighted/hover background `var(--t-background-transparent-light)`.
- Focus-visible outline of `2px solid var(--t-color-blue)` with `outline-offset: 1px`.
- Disabled entries muted through tertiary font color and transparent hover background.

These values make menu item visuals distinct from other buttons while keeping consistent spacing and focus behavior.

**Section sources**
- [primitives.css:328-L378](file://rust/crates/front-app/assets/primitives.css#L328-L378)

### Tooltip Popup Behavior
Tooltip popups use:
- Backdrop blur and configurable max inline width (`300px` or available viewport width).
- Fade and optional directional transitions for top, bottom, left, and right placements.
- Hidden-state and ending-transition pointer-event gating.
- Reduced-motion disabling of animations.

**Section sources**
- [primitives.css:244-L306](file://rust/crates/front-app/assets/primitives.css#L244-L306)

### Dialog, Popover, and Select Overlays
- Dialog viewport centers content, constrains maximum height using `100dvh`, and applies blur backdrops.
- Popover content uses backdrop filtering, a translucent background, medium border radius, strong shadows, and placement-side offsets.
- Select popup is fixed-position, scrollable, and sized relative to anchor dimensions and available view size.

**Section sources**
- [primitives.css:22-L110](file://rust/crates/front-app/assets/primitives.css#L22-L110)
- [primitives.css:116-L200](file://rust/crates/front-app/assets/primitives.css#L116-L200)
- [primitives.css:202-L243](file://rust/crates/front-app/assets/primitives.css#L202-L243)

### Relationship to Existing Parity Documentation
The current shared FloatingUi container corner-shape block is separate from any previously documented legacy radius mismatch. There is no explicit `32px` lg radius assignment in the analyzed CSS for these overlays; instead, the unified block applies `superellipse(2.2)` alongside `border-radius: var(--t-border-radius-md)`. Menu item styling remains explicitly `12px` radius, consistent with earlier analysis.

Where parity reports describe differences between upstream reference behavior and Nudge’s overlay shell, consult [UI_PARITY.md](file://rust/UI_PARITY.md) alongside this CSS section, since implementation evidence and parity notes cover different perspectives of the same visual system.

**Section sources**
- [primitives.css:1-L587](file://rust/crates/front-app/assets/primitives.css#L1-L587)
- [UI_PARITY.md:1-500](file://rust/UI_PARITY.md#L1-L500)

## Dependency Analysis
Shared helpers and tokens are imported by these components:

```mermaid
graph LR
  Buttons["components::button<br/>join_classes, ButtonVariant, ButtonColor"] --> Badge
  Buttons --> Tag
  Buttons --> Chip
  Buttons --> Avatar
  Buttons --> IconButton

  Icons["icons::Icon"] --> Toast
  Tokens["tokens::HUES / color / Scheme"] --> Tag
  Tokens --> Avatar

  DomId["next_dom_id"] --> Toast
```

**Diagram sources**
- [toast.rs:1-8](file://rust/crates/front-ui/src/components/toast.rs#L1-L8)
- [badge.rs:1-3](file://rust/crates/front-ui/src/components/badge.rs#L1-L3)
- [tag.rs:1-4](file://rust/crates/front-ui/src/components/tag.rs#L1-L4)
- [chip.rs:1-3](file://rust/crates/front-ui/src/components/chip.rs#L1-L3)
- [avatar.rs:1-4](file://rust/crates/front-ui/src/components/avatar.rs#L1-L4)
- [icon_button.rs:1-7](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L7)

Coupling characteristics:
- Most components depend on the shared `join_classes` utility and emit CSS-driven data attributes. This keeps them cohesive and reduces cross-component logic duplication.
- Toast depends on icon names, color values, and a DOM id generator, but remains decoupled from global toast management logic.
- Avatar and Tag consume theme tokens; they do not mutate application state.

**Section sources**
- [toast.rs:1-8](file://rust/crates/front-ui/src/components/toast.rs#L1-L8)
- [badge.rs:1-3](file://rust/crates/front-ui/src/components/badge.rs#L1-L3)
- [tag.rs:1-4](file://rust/crates/front-ui/src/components/tag.rs#L1-L4)
- [chip.rs:1-3](file://rust/crates/front-ui/src/components/chip.rs#L1-L3)
- [avatar.rs:1-4](file://rust/crates/front-ui/src/components/avatar.rs#L1-L4)
- [icon_button.rs:1-7](file://rust/crates/front-ui/src/components/icon_button.rs#L1-L7)

## Performance Considerations
- **Avoid unnecessary re-renders**: Toast should be keyed or filtered by caller state so that dismissing one toast does not rebuild unrelated toasts.
- **Limit concurrent toasts**: A large number of simultaneously visible toasts increases DOM nodes and animations. Consider capping concurrent notifications or merging similar messages at the caller level.
- **Use CSS variables and data attributes**: All components primarily rely on presentational CSS rather than expensive computed styles. This favors GPU-accelerated transitions and minimizes layout thrashing.
- **Avatar hash computation**: Name hashing runs once per avatar instance; avoid repeatedly reconstructing identical avatar models in tight loops. Prefer memoization of user objects when generating avatars frequently.
- **Overlay repaint costs**: Popover, menu, select, tooltip, and dialog overlays use backdrop blur and transitions. Repeatedly mounting many heavy overlays can increase compositing work; reuse shared overlays rather than creating redundant layers when possible.

[No sources needed since this section provides general guidance]

## Accessibility Guide
| Component | Role, Labels, and Focus Behavior | Recommendations |
|---|---|---|
| Toast | Uses `role="status"` for non-critical messages and `role="alert"` for errors. Contains `aria-live="polite"`. Close button has `aria-label="Close"`. | For critical failure flows, choose error tone. Do not rely only on color; include descriptive title and description. |
| ToastViewport | Provides a notification region with `role="region"` and `aria-label="Notifications"`. | Ensure the viewport is reachable semantically and not hidden from assistive technologies unintentionally. |
| IconButton | Renders a `<button type="button">`. Inner icon span is `aria-hidden="true"`. Tooltip anchor provides additional `aria-label` when configured. | Prefer explicit tooltips or surrounding descriptive text when the icon alone is ambiguous. |
| Badge | Presentational span without intrinsic semantics. | Pair with visible text or adjacent controls that carry full meaning. |
| Tag | Container span; its internal icon is `aria-hidden="true"`. | Include sufficient label text; do not convey status solely through color. |
| Chip | `<div>` container with no built-in interactive role. | If selectable, wrap or pair with a focused, interactive control and expose selection state to assistive technology. |
| Avatar | Image has `alt=name`; fallback initial span is `aria-hidden="true"`. | When avatars are decorative, consider suppressing image noise; when they represent people, keep meaningful names. |

### Focus Management
- Toast automatically mounts a close button with `tabindex="0"`; callers who remove the toast should ensure focus moves to a reasonable location if programmatic focus change is required.
- IconButton is a native button and participates naturally in tab order.
- Tag and Chip are presentational by default; if they trigger actions, callers must provide keyboard handlers and appropriate focus management.
- Shared menu and tab elements show visible focus outlines; consumers should preserve that behavior when extending overlays.

### Screen Reader Compatibility
- Toast relies on standard live region semantics for gradual or polite announcements.
- IconButton tooltips are exposed through `data-tooltip` and an explicit `aria-label` when provided.
- Avatar images have `alt` text derived from the supplied name; fallback initials are visually presented but excluded from the accessibility tree.

**Section sources**
- [toast.rs:201-354](file://rust/crates/front-ui/src/components/toast.rs#L201-L354)
- [avatar.rs:145-176](file://rust/crates/front-ui/src/components/avatar.rs#L145-L176)
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)
- [primitives.css:328-L378](file://rust/crates/front-app/assets/primitives.css#L328-L378)

## Responsive Design Considerations
- **Toasts**: Positioning is driven by CSS classes and viewport-level styles. Long titles and descriptions should wrap cleanly; if the toast contains complex bodies, make sure the parent container allows flexible width without overflowing screens.
- **Badges and Tags**: They are inline-presentational elements; prefer short labels and use truncation wisely for smaller viewports.
- **Chips**: Enable truncation for long selection labels and avoid nesting too many chips horizontally on narrow screens. Use column layouts in mobile views when chips form extensive filter bars.
- **Avatars**: Sizes are mapped to concrete widths and font sizes; scale them down for dense layouts like data-table rows.
- **IconButton**: Size mappings collapse some icon sizes into underlying button sizes; test touch targets across devices to confirm adequate hit areas.
- **Overlays**: Popovers, menus, selects, and tooltips constrain width using available view measurements. On very small screens, verify that overlay positioning and truncated text remain usable.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
| Problem | Likely Cause | Resolution |
|---|---|---|
| Toast never disappears | Missing `on_dismiss` or `duration` callback | Supply both `duration` and `on_dismiss` to enable auto-dismissal, or handle manual closing through consumer state. |
| Error toast is not announced critically | Using info or success tone instead of error | Select `ToastTone::Error` so the role becomes `alert` and the warning semantics are applied. |
| Avatar falls back to initial unexpectedly | Empty `image_url` or missing image resource | Provide a valid `image_url`; verify network access and CORS rules. Keep `name` set so initials remain available. |
| Tooltip not shown for IconButton | Missing `tooltip` prop or tooltip integration not mounted | Provide a non-empty `tooltip` value and ensure any tooltip host consumes `data-tooltip` on the anchor. |
| Tag rejects theme color | Invalid or unregistered color string | Use a hue from the theme token set or the special `transparent` value; avoid arbitrary strings. |
| Chip looks inactive despite being intended as clickable | `clickable` flag omitted | Set `clickable=true` to enable click-oriented styling and state emission, even though the component itself does not add native click semantics. |
| Menu or popover corners look sharper or flatter than expected | Corner-shape browser support affects `superellipse(2.2)` fallback | Check whether `corner-shape: squircle` is supported by the target browser; inspect the active `corner-shape` and `border-radius` properties in developer tools. |
| Menu items feel too crowded | Padding may be insufficient for touch targets | Adjust surrounding spacing or ensure menu content meets minimum interactive heights; do not override `.t-menu-item` min-height without confirming accessibility. |

**Section sources**
- [toast.rs:201-354](file://rust/crates/front-ui/src/components/toast.rs#L201-L354)
- [tag.rs:78-146](file://rust/crates/front-ui/src/components/tag.rs#L78-L146)
- [chip.rs:85-151](file://rust/crates/front-ui/src/components/chip.rs#L85-L151)
- [avatar.rs:119-176](file://rust/crates/front-ui/src/components/avatar.rs#L119-L176)
- [icon_button.rs:69-128](file://rust/crates/front-ui/src/components/icon_button.rs#L69-L128)
- [primitives.css:328-L378](file://rust/crates/front-app/assets/primitives.css#L328-L378)
- [primitives.css:500-L587](file://rust/crates/front-app/assets/primitives.css#L500-L587)

## Conclusion
These six components form a consistent feedback and status layer:
- Use **Toast** for transient notifications and operational messages.
- Use **Badge**, **Tag**, and **Chip** for declarative metadata, filtering, and categorization.
- Use **Avatar** to represent users or entities visually and semantically.
- Use **IconButton** for space-efficient actions, especially those supported by tooltips and loading states.

They share a data-attribute–driven styling model and Leptos-native prop patterns. Treat Toast as the primary lifecycle-controlled component, and treat Badge, Tag, Chip, Avatar, and IconButton as presentational or lightly behavioral wrappers designed to compose well with higher-level state. They also integrate with shared overlay primitives whose corner shapes and focus behavior are governed by the repository’s CSS.

[No sources needed since this section summarizes without analyzing specific files]