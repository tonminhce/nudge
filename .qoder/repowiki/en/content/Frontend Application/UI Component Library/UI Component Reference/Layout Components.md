# Layout Components

<cite>
**Referenced Files in This Document**
- [side_panel.rs](file://rust/crates/front-ui/src/components/side_panel.rs)
- [tabs.rs](file://rust/crates/front-ui/src/components/tabs.rs)
- [breadcrumb.rs](file://rust/crates/front-ui/src/components/breadcrumb.rs)
- [separator.rs](file://rust/crates/front-ui/src/components/separator.rs)
- [components.rs](file://rust/crates/front-ui/src/components.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [side_panel.rs](file://rust/crates/front-app/src/side_panel.rs)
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

## Introduction
This document describes four layout-oriented UI primitives built with Leptos:

- SidePanel and NavigationDrawer for persistent or floating side regions.
- Tabs, TabList, and TabPanel for tabbed content with full keyboard navigation.
- Breadcrumb for hierarchical page navigation.
- Separator for decorative or semantic section dividers.

These components are intended to be composed into consistent application shells, record views, setting pages, and navigational surfaces. They expose props, DOM attributes, slot areas, class constants, and accessibility attributes suitable for both styling and assistive technology.

## Project Structure
The primitives live under `front-ui`, which re-exports every component through its central `components` module. The application shell in `front-app` composes these primitives into a workspace layout and record-side panel behavior.

```mermaid
graph TB
  FrontUI["front-ui components<br/>side_panel.rs"] --> AppLayout["Application layout<br/>front-app layout.rs"]
  FrontUITabs["front-ui components<br/>tabs.rs"] --> ApplicationTabs["Tabbed screens in app pages"]
  FrontUIBread["front-ui components<br/>breadcrumb.rs"] --> ApplicationBreadcrumbs["Breadcrumb regions in app pages"]
  FrontUISep["front-ui components<br/>separator.rs"] --> ApplicationSeparators["Section separators in app UI"]
  ReExports["Components re-exports<br/>components.rs"] --> FrontUI
  ReExports --> FrontUITabs
  ReExports --> FrontUIBread
  ReExports --> FrontUISep
```

**Diagram sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)
- [layout.rs:1-238](file://rust/crates/front-app/src/layout.rs#L1-L238)

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)

## Core Components

### SidePanel and NavigationDrawer

`SidePanel` renders a slided side region that hides by collapsing its width while keeping the underlying aside element’s token width. It exposes:

- Props: `open`, optional width, children, and an additional class string.
- Slots: A single child slot rendered inside the panel content area.
- Width constraints: Enforced at runtime between the minimum and maximum values.
- Classes: A wrapper div, the aside itself, a header region, and the content region.
- Attributes: A `data-open` attribute indicating open/closed state.
- Header sizing: Uses a shared app-header height constant.

`NavigationDrawer` renders a `<nav>` with a collapsed or default width. It includes:

- Props: `collapsed` and children.
- Slot: Children become drawer content.
- Accessibility: An `aria-label="Navigation"` label on the container.
- State: `data-collapsed` indicates collapsed state.
- Default width: Uses the configured default unless collapsed.

`AppHeader` is also provided as a fixed-height header container sharing the same height constant as the side panel header space.

| Attribute | Where Set | Meaning |
|---|---|---|
| `data-open` | Wrapper and aside when open | Indicates whether the SidePanel is visible |
| `data-collapsed` | NavigationDrawer | Indicates collapsed navigation drawer |
| `aria-label="Navigation"` | NavigationDrawer container | Identifies navigation landmark for screen readers |
| CSS `width` | Inline style | Controls panel and drawer widths |
| Header block size | Inline style | Keeps header height aligned with panel spacing |

**Styling customization options:**

- Override or extend the exported class constants for wrapper, root aside, header, and content elements.
- Provide an additional class name through the prop; it is merged alongside the default class.
- Control visual appearance with the inline width style and data attributes.
- Keep the header height consistent by following the shared height constant through your own header implementation.

**Section sources**
- [side_panel.rs:1-120](file://rust/crates/front-ui/src/components/side_panel.rs#L1-L120)
- [side_panel.rs:120-169](file://rust/crates/front-ui/src/components/side_panel.rs#L120-L169)

#### Responsive Behavior
There is no internal viewport-width media query in `SidePanel` or `NavigationDrawer`. Their responsiveness comes from how the application controls `open` or `collapsed`:

- The app-level logic can compute a desired width based on the viewport and clamp it between configured min/max values.
- A mobile breakpoint constant exists but is defined as design documentation rather than applied automatically by the primitive.
- The side panel’s closed state sets wrapper width to zero while preserving the token width on the actual aside.

This means responsive layout should be managed by the parent application using these dimensions, not by changing the primitive’s internals.

**Section sources**
- [side_panel.rs:5-21](file://rust/crates/front-ui/src/components/side_panel.rs#L5-L21)
- [side_panel.rs:63-97](file://rust/crates/front-ui/src/components/side_panel.rs#L63-L97)
- [side_panel.rs:120-138](file://rust/crates/front-ui/src/components/side_panel.rs#L120-L138)

### Tabs

The tabs system is composed from three cooperating pieces.

#### Tabs Context
The outer `Tabs` component owns selection state, provides a stable ID prefix, supports controlled or uncontrolled usage, preserves mounted content, and tracks orientation.

| Prop | Default | Behavior |
|---|---:|---|
| `default_value` | Empty string | Initial selected tab value when not controlled |
| `value` | None | Optional signal that makes the component controlled |
| `on_value_change` | None | Callback invoked whenever the active tab changes |
| `keep_mounted` | false | When true, keeps each tab panel mounted even when inactive |
| `orientation` | Horizontal | Sets horizontal or vertical orientation |

It also supplies:

- A context storing selected value, control mode, change callback, mounting behavior, and orientation.
- Stable IDs prefixed with a generated DOM identifier.
- A root container marked with a data-orientation attribute.

#### TabList
`TabList` renders interactive tab buttons and an animated indicator.

| Prop | Default | Meaning |
|---|---:|---|
| `tabs` | Required | Array of `TabItem` objects |
| `size` | Small | One of compact, small, or medium |
| `variant` | Plain | Visual variant |
| `orientation` | Context orientation | Overrides context orientation if provided |
| `loop_focus` | false | Whether arrow-key navigation wraps around |
| `class` | None | Additional class string |

Key behaviors:

- Each tab button receives role `tab`, `aria-selected`, `aria-controls` to its panel, and either `disabled` or `aria-disabled`.
- Focus tracking maintains a focused index and highlighted tab for keyboard-only users.
- Enter and Space select the currently focused tab.
- Arrow keys navigate horizontally in horizontal orientation and vertically in vertical orientation.
- Home/End jump to first/last enabled tab.
- Disabled tabs are skipped during focus navigation.
- An indicator spans the selected tab using layout-aware positioning, RTL awareness, and resize observation.

#### TabPanel
`TabPanel` renders one panel identified by its `value` and associated with the corresponding tab via `aria-labelledby`.

| Prop | Default | Meaning |
|---|---|---|
| `value` | None | Matches the selected tab’s value |
| `children` | None | Content rendered only when shown |
| `class` | None | Additional class string |

Behavior:

- The panel has role `tabpanel`.
- Hidden panels use the `hidden` attribute and receive `-1` tabindex; visible panels receive `0`.
- If `keep_mounted` is true, panel content stays mounted and hidden through visibility rather than removal.

**Accessibility summary:**

- Keyboard: Left/Right for horizontal tabs, Up/Down for vertical tabs, Home/End, Enter/Space.
- Screen reader: Tablist, tab, and tabpanel roles; aria-selected, aria-controls, aria-labelledby; disabled state exposure.
- Focused tab visually highlighted through `data-highlighted`; selected tab through `data-active`.

**Section sources**
- [tabs.rs:1-120](file://rust/crates/front-ui/src/components/tabs.rs#L1-L120)
- [tabs.rs:120-200](file://rust/crates/front-ui/src/components/tabs.rs#L120-L200)
- [tabs.rs:201-350](file://rust/crates/front-ui/src/components/tabs.rs#L201-L350)
- [tabs.rs:350-500](file://rust/crates/front-ui/src/components/tabs.rs#L350-L500)
- [tabs.rs:500-600](file://rust/crates/front-ui/src/components/tabs.rs#L500-L600)
- [tabs.rs:600-731](file://rust/crates/front-ui/src/components/tabs.rs#L600-L731)

### Breadcrumb

`Breadcrumb` renders a semantic list of navigation steps.

| Prop | Default | Meaning |
|---|---|---|
| `items` | Required | Vector of breadcrumb entries |
| `class` | None | Additional class string |

Each entry is a `BreadcrumbItem` with:

- `label`: The displayed text.
- `href`: An empty href marks the current item; a non-empty href creates a link.

Rendering rules:

- Root element is a `<nav>` labeled “Breadcrumb”.
- Items are placed in an ordered list.
- Each item is an `<li>` with `data-current` reflecting the final item.
- The final item always receives `aria-current="page"`.
- Non-final items include a `/` separator marked `aria-hidden="true"`.
- Current items render a span; previous items render links when href is present.

**Section sources**
- [breadcrumb.rs:1-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L1-L108)
- [breadcrumb.rs:108-158](file://rust/crates/front-ui/src/components/breadcrumb.rs#L108-L158)

### Separator

`Separator` is a thin, customizable divider.

| Prop | Default | Meaning |
|---|---|---|
| `orientation` | Horizontal | `horizontal` or `vertical` |
| `decorative` | true | Determines whether the separator is purely visual or semantic |
| `class` | None | Additional class string |

Accessibility model:

- Decorative separator: Visually styled but hidden from accessibility trees using `aria-hidden="true"`. No explicit role or aria-orientation.
- Semantic separator: Receives role `separator` and matching `aria-orientation`, making it meaningful to assistive technologies.

Data attributes include `data-orientation`.

**Section sources**
- [separator.rs:1-68](file://rust/crates/front-ui/src/components/separator.rs#L1-L68)
- [separator.rs:68-83](file://rust/crates/front-ui/src/components/separator.rs#L68-L83)

## Architecture Overview

The overall composition connects reusable frontend primitives to application-level layouts and behaviors.

```mermaid
graph TD
  subgraph "front-ui"
    SidePanel["SidePanel<br/>Props: open, width, children, class"]
    NavDrawer["NavigationDrawer<br/>Props: collapsed, children"]
    AppHeaderComp["AppHeader<br/>Fixed height header"]
    TabsRoot["Tabs<br/>Context owner"]
    TabListCmp["TabList<br/>Interactive tabs"]
    TabPanelCmp["TabPanel<br/>Content panes"]
    BreadcrumbCmp["Breadcrumb<br/>Hierarchical navigation"]
    SeparatorCmp["Separator<br/>Decorative/semantic divider"]
  end

  subgraph "front-app"
    WorkspaceLayout["WorkspaceLayout"]
    RoutedRecordSidePanel["RoutedRecordSidePanel"]
  end

  SidePanel --> WorkspaceLayout
  NavDrawer --> WorkspaceLayout
  AppHeaderComp --> WorkspaceLayout
  WorkspaceLayout --> RoutedRecordSidePanel
  RoutedRecordSidePanel --> SidePanel
  TabsRoot --> TabListCmp
  TabListCmp --> TabPanelCmp
  BreadcrumbCmp --> WorkspaceLayout
  SeparatorCmp --> WorkspaceLayout
```

**Diagram sources**
- [side_panel.rs:34-97](file://rust/crates/front-ui/src/components/side_panel.rs#L34-L97)
- [tabs.rs:100-180](file://rust/crates/front-ui/src/components/tabs.rs#L100-L180)
- [tabs.rs:350-500](file://rust/crates/front-ui/src/components/tabs.rs#L350-L500)
- [breadcrumb.rs:30-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L30-L108)
- [separator.rs:15-68](file://rust/crates/front-ui/src/components/separator.rs#L15-L68)
- [layout.rs:80-238](file://rust/crates/front-app/src/layout.rs#L80-L238)

**Section sources**
- [side_panel.rs:34-138](file://rust/crates/front-ui/src/components/side_panel.rs#L34-L138)
- [tabs.rs:88-180](file://rust/crates/front-ui/src/components/tabs.rs#L88-L180)
- [tabs.rs:350-731](file://rust/crates/front-ui/src/components/tabs.rs#L350-L731)
- [breadcrumb.rs:30-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L30-L108)
- [separator.rs:15-68](file://rust/crates/front-ui/src/components/separator.rs#L15-L68)
- [layout.rs:80-238](file://rust/crates/front-app/src/layout.rs#L80-L238)

## Detailed Component Analysis

### SidePanel Composition Example

A typical application layout places:

1. A top banner using the shared header height.
2. A NavigationDrawer for primary navigation.
3. A main content area.
4. A SidePanel for contextual details such as a selected record.

Responsive behavior is implemented at the application layer:

- On narrow viewports, set `open=false`.
- On wider viewports, toggle `open` according to user interaction.
- Clamp computed width to the configured range.

```mermaid
sequenceDiagram
  participant Shell as "Application shell"
  participant Drawer as "NavigationDrawer"
  participant Main as "Main content"
  participant Panel as "SidePanel"

  Shell->>Shell: Compute open and width from viewport
  Shell->>Panel: Pass open and width
  Panel-->>Shell: Render with wrapper and aside styles
  Shell->>Drawer: Render collapsed or expanded
  Shell->>Main: Render current route/page
```

**Diagram sources**
- [side_panel.rs:63-97](file://rust/crates/front-ui/src/components/side_panel.rs#L63-L97)
- [side_panel.rs:100-138](file://rust/crates/front-ui/src/components/side_panel.rs#L100-L138)
- [layout.rs:160-238](file://rust/crates/front-app/src/layout.rs#L160-L238)

**Section sources**
- [side_panel.rs:34-138](file://rust/crates/front-ui/src/components/side_panel.rs#L34-L138)

#### Width Validation
SidePanel asserts that the width belongs to the allowed range. If a width outside the configured bounds is provided, rendering panics. This enforces design constraints at construction time.

```mermaid
flowchart TD
  Start["Receive width prop"] --> UseDefault["Use default width if none"]
  UseDefault --> Validate{"Width within<br/>min to max?"}
  Validate -->|"No"| Panic["Runtime panic enforcing constraints"]
  Validate -->|"Yes"| RenderWrapper["Render wrapper with visible or zero width"]
  RenderWrapper --> RenderAside["Render aside with token width"]
  RenderAside --> RenderChildren["Render children in content area"]
```

**Diagram sources**
- [side_panel.rs:63-97](file://rust/crates/front-ui/src/components/side_panel.rs#L63-L97)

**Section sources**
- [side_panel.rs:63-73](file://rust/crates/front-ui/src/components/side_panel.rs#L63-L73)
- [side_panel.rs:139-169](file://rust/crates/front-ui/src/components/side_panel.rs#L139-L169)

### Tabs Composition Example

A common tabbed interface uses:

- `Tabs` as the state owner.
- `TabList` providing the tab buttons.
- Multiple `TabPanel`s providing page content.

For complex panels, set `keep_mounted=true` so that panel content remains mounted during transitions. This avoids remounting expensive content but may increase memory usage.

```mermaid
sequenceDiagram
  participant View as "Parent view"
  participant TabsRoot as "Tabs"
  participant List as "TabList"
  participant Panel as "TabPanel"

  View->>TabsRoot: Mount with default or controlled value
  TabsRoot->>TabsRoot: Create stable prefix and context
  TabsRoot->>List: Provide selected state and change callback
  List->>List: Render tab buttons and indicator
  List->>TabsRoot: Request value change on click/select
  TabsRoot->>List: Update selected tab
  List->>Panel: Activate panel by matching value
```

**Diagram sources**
- [tabs.rs:100-180](file://rust/crates/front-ui/src/components/tabs.rs#L100-L180)
- [tabs.rs:350-500](file://rust/crates/front-ui/src/components/tabs.rs#L350-L500)
- [tabs.rs:500-600](file://rust/crates/front-ui/src/components/tabs.rs#L500-L600)

**Section sources**
- [tabs.rs:100-180](file://rust/crates/front-ui/src/components/tabs.rs#L100-L180)
- [tabs.rs:350-600](file://rust/crates/front-ui/src/components/tabs.rs#L350-L600)

#### Tab Keyboard Navigation Flow

```mermaid
flowchart TD
  KeyDown["User presses key"] --> ModifierCheck{"Modifier key pressed?"}
  ModifierCheck -->|"Alt/Ctrl/Meta/Shift"| Ignore["Ignore"]
  ModifierCheck -->|"None"| ActionCheck{"Enter or Space?"}
  ActionCheck -->|"Yes"| SelectFocused["Select focused tab"]
  ActionCheck -->|"No"| ValidDirection{"Arrow or Home/End valid for orientation?"}
  ValidDirection -->|"No"| Ignore
  ValidDirection -->|"Yes"| NextEnabled["Find next enabled tab"]
  NextEnabled --> Wrap{"Wrap around?"}
  Wrap -->|Disabled wrap| ReturnNone["Return without navigating"]
  Wrap -->|Allowed| MoveFocus["Move focused index and move focus"]
  SelectFocused --> TriggerCallback["Invoke onChange and update state"]
  MoveFocus --> RepositionIndicator["Reposition animated indicator"]
```

**Diagram sources**
- [tabs.rs:201-320](file://rust/crates/front-ui/src/components/tabs.rs#L201-L320)
- [tabs.rs:450-550](file://rust/crates/front-ui/src/components/tabs.rs#L450-L550)

**Section sources**
- [tabs.rs:201-320](file://rust/crates/front-ui/src/components/tabs.rs#L201-L320)
- [tabs.rs:450-550](file://rust/crates/front-ui/src/components/tabs.rs#L450-L550)

### Breadcrumb Composition Example

A breadcrumb fits above content regions where hierarchy matters:

- A root breadcrumb component.
- Previous steps with links.
- A final step marking the current page.

Example composition pattern:

1. Create earlier items with label and href.
2. Create the current item with label and an empty href.
3. Place the breadcrumb beneath the page title or beside actions.

```mermaid
flowchart TD
  Items["Breadcrumb items"] --> FinalItem{"Is this the last item?"}
  FinalItem -->|"Yes"| CurrentSpan["Render span with aria-current"]
  FinalItem -->|"No"| LinkOrSpan["Render link if href exists<br/>Otherwise span"]
  LinkOrSpan --> Separator["Append separator after non-final items"]
  CurrentSpan --> End["Final step ends sequence"]
  Separator --> End
```

**Diagram sources**
- [breadcrumb.rs:45-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L45-L108)

**Section sources**
- [breadcrumb.rs:10-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L10-L108)

### Separator Usage Patterns

Separator works well in two scenarios:

1. **Visual grouping**: Use decorative separators with the default settings to split rows, sections, or form fields.
2. **Semantic separation**: Set `decorative=false` and match orientation when separating meaningful regions, such as toolbar sections, list groups, or accessible progress-like boundaries.

```mermaid
flowchart TD
  Props["Orientation and decorative props"] --> Decision{"Decorative?"}
  Decision -->|"Yes"| HideFromA11y["Apply aria-hidden<br/>Hide from assistive technology"]
  Decision -->|"No"| RoleSeparator["Apply role=separator<br/>Expose aria-orientation"]
  HideFromA11y --> OutputDiv["Render div with data-orientation"]
  RoleSeparator --> OutputDiv
```

**Diagram sources**
- [separator.rs:15-68](file://rust/crates/front-ui/src/components/separator.rs#L15-L68)

**Section sources**
- [separator.rs:1-68](file://rust/crates/front-ui/src/components/separator.rs#L1-L68)

## Dependency Analysis

All layout components share lightweight helpers and conventions:

- They import `join_classes` from the shared button utilities for safe class merging.
- They export exported class-name constants for styling hooks.
- Tabs relies on a shared DOM ID generator and overlay support keyboard helper.
- The application layout imports configuration constants from the side panel, allowing the app to clamp panel widths against the same boundaries.

```mermaid
graph LR
  ButtonUtil["Shared classes helper<br/>button.join_classes"] --> SidePanelMod["Side panel module"]
  ButtonUtil --> TabsMod["Tabs module"]
  ButtonUtil --> BreadcrumbMod["Breadcrumb module"]
  ButtonUtil --> SeparatorMod["Separator module"]
  FrontUIDOM["DOM ID generator<br/>next_dom_id"] --> TabsMod
  OverlayKeyboard["Keyboard helpers<br/>overlay_support"] --> TabsMod
  AppLayout["front-app layout"] --> SidePanelConsts["Side panel width constants"]
  SidePanelConsts --> AppLayout
```

**Diagram sources**
- [side_panel.rs:1-21](file://rust/crates/front-ui/src/components/side_panel.rs#L1-L21)
- [tabs.rs:1-10](file://rust/crates/front-ui/src/components/tabs.rs#L1-L10)
- [breadcrumb.rs:1-4](file://rust/crates/front-ui/src/components/breadcrumb.rs#L1-L4)
- [separator.rs:1-4](file://rust/crates/front-ui/src/components/separator.rs#L1-L4)
- [components.rs:52-60](file://rust/crates/front-ui/src/components.rs#L52-L60)
- [layout.rs:1-40](file://rust/crates/front-app/src/layout.rs#L1-L40)

**Section sources**
- [components.rs:1-60](file://rust/crates/front-ui/src/components.rs#L1-L60)
- [tabs.rs:1-10](file://rust/crates/front-ui/src/components/tabs.rs#L1-L10)
- [layout.rs:1-40](file://rust/crates/front-app/src/layout.rs#L1-L40)

## Performance Considerations

- SidePanel does not mount complex content conditionally; it collapses width instead of destroying the DOM tree. Its animation strategy is simple inline width manipulation, which is cheap.
- The application layer may manage background overflow and inert states around the panel. That work is external to the primitive and should be kept bounded to avoid heavy global queries.
- TabPanel can keep content mounted when `keep_mounted=true`. Prefer this only when remounting causes noticeable state loss or expensive initialization.
- Tabs positions its indicator lazily and observes list resizing. Resize observers and animation frames are reasonable, but large numbers of tab lists still add browser overhead.
- Breadcrumb and Separator perform minimal DOM operations and are low-cost building blocks for larger layouts.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### SidePanel width validation failure
- Symptom: Panics during rendering when width is below the minimum or above the maximum.
- Cause: Width prop violates the enforced constraint.
- Fix: Pass a width between the configured minimum and maximum values. Let the application clamp the width against viewport size before calling the component.

**Section sources**
- [side_panel.rs:63-73](file://rust/crates/front-ui/src/components/side_panel.rs#L63-L73)
- [side_panel.rs:144-157](file://rust/crates/front-ui/src/components/side_panel.rs#L144-L157)

### SidePanel appears invisible
- Symptom: Nothing shows when `open=false`.
- Cause: Wrapper width is set to zero.
- Fix: Toggle `open=true` from parent state; preserve the aside’s token width internally.

**Section sources**
- [side_panel.rs:74-97](file://rust/crates/front-ui/src/components/side_panel.rs#L74-L97)

### Tabs arrow keys do not switch tabs
- Symptom: Arrow keys appear ignored or skip unexpected tabs.
- Cause: Orientation mismatch or modifier keys pressed.
- Fix:
  - Ensure the orientation matches the intended layout.
  - Confirm that navigation keys match orientation: left/right for horizontal, up/down for vertical.
  - Avoid Alt, Ctrl, Meta, or Shift combinations.
  - For wrapped navigation, enable `loop_focus`.
  - Check that disabled tabs are expected to be skipped.

**Section sources**
- [tabs.rs:201-320](file://rust/crates/front-ui/src/components/tabs.rs#L201-L320)
- [tabs.rs:450-550](file://rust/crates/front-ui/src/components/tabs.rs#L450-L550)

### Tab indicator is misaligned
- Symptom: The active tab highlight is offset.
- Causes:
  - Indicator positioned before layout is available.
  - Container resized asynchronously.
  - Right-to-left direction affects horizontal placement.
- Fixes:
  - Allow the built-in animation frame and resize observer to run.
  - Avoid hiding the tab list before the first layout pass.
  - Ensure proper document direction when using right-to-left locales.

**Section sources**
- [tabs.rs:320-380](file://rust/crates/front-ui/src/components/tabs.rs#L320-L380)
- [tabs.rs:450-500](file://rust/crates/front-ui/src/components/tabs.rs#L450-L500)

### Breadcrumb not announced correctly by screen readers
- Symptom: Assistive technology does not recognize the breadcrumb navigation.
- Cause: Wrong markup structure.
- Fix:
  - Use the component’s `<nav>` and ordered-list structure.
  - Ensure the final item has `aria-current="page"`.
  - Avoid manually overriding semantic attributes unless necessary.

**Section sources**
- [breadcrumb.rs:30-108](file://rust/crates/front-ui/src/components/breadcrumb.rs#L30-L108)

### Separator announced unexpectedly
- Symptom: Screen readers announce a separator when it should be decorative.
- Cause: `decorative=false` exposes `role="separator"` and orientation.
- Fix:
  - Leave `decorative=true` for purely visual lines.
  - Set `decorative=false` only when the separator conveys meaning.

**Section sources**
- [separator.rs:15-68](file://rust/crates/front-ui/src/components/separator.rs#L15-L68)

## Conclusion

These four primitives provide a reliable foundation for application layout:

- SidePanel and NavigationDrawer offer structured side regions with width tokens, stateful presentation, and minimal layout assumptions.
- Tabs deliver ARIA-compliant tabbed navigation with careful attention to keyboard flow, orientation, and panel association.
- Breadcrumb offers a clear, semantically correct breadcrumb experience driven by a simple item list.
- Separator provides a consistent divider with explicit decorative versus semantic modes.

They are designed to compose cleanly: the application shell can place a header, navigation drawer, main content, breadcrumbs, and conditional panels, while Tabs separates unrelated functional regions. Styling should rely on the exported class constants, data attributes, and the props that control structural state. Accessibility should be treated as part of the contract: use semantic roles where meaningful, preserve keyboard navigation, and keep screen reader hints like aria-label and aria-current intact.