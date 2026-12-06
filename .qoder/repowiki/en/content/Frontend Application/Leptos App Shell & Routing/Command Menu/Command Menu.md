# Command Menu

<cite>
**Referenced Files in This Document**
- [command_menu.rs](file://rust/crates/front-app/src/command_menu.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [hotkeys.rs](file://rust/crates/front-app/src/hotkeys.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [command-menu.css](file://rust/crates/front-app/assets/command-menu.css)
- [index.html](file://rust/crates/front-app/index.html)
- [capture-command-menu.mjs](file://rust/tools/capture-command-menu.mjs)
- [probe-cmd.mjs](file://rust/tools/probe-cmd.mjs)
- [reference-command-menu-items-probe.py](file://rust/tools/reference-command-menu-items-probe.py)
- [shell-conditional-availability-e2e.mjs](file://rust/tools/shell-conditional-availability-e2e.mjs)
- [port-command-menu-items.json](file://rust/parity/ui/port-command-menu-items.json)
- [reference-command-menu-items.json](file://rust/parity/ui/reference-command-menu-items.json)
- [shell-conditional-availability-summary.json](file://rust/parity/ui/shell-conditional-availability-summary.json)
- [shell-conditional-availability-port.json](file://rust/parity/ui/shell-conditional-availability-port.json)
- [shell-conditional-availability-reference.json](file://rust/parity/ui/shell-conditional-availability-reference.json)
- [command-menu-reference.json](file://rust/parity/ui/command-menu-reference.json)
- [command-menu-nudge-after.json](file://rust/parity/ui/command-menu-nudge-after.json)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Command Menu Test Surface](#command-menu-test-surface)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document describes the Command Menu implementation that was ported to match the upstream 2.61.0 reference layout. The feature is a globally reachable search-and-navigation overlay for commands, record creation, object navigation, and searchable records. It integrates with workspace metadata, contextual availability expressions, avatar rendering, safe routing, and four captured UI states: default, filtered, typed query, and results.

A major change from earlier versions is the object filter popup used when opening a command menu. Instead of a simple class-driven selection row, it now mirrors the reference popup structure: an “Object” header, a client-side search-input row, a separator, grouped selectable options under `role="group"`, dynamic object icons generated through `front_ui::icons::color::object_icon_color`, selected state driven by `data-selected` rather than a `.selected` CSS class, an all-objects option using cube/circle icon semantics, and a “Show hidden objects” pill switch controlled by `aria-checked`.

Command payloads are also mapped through workspace metadata routes so engine-level keys resolve to correct object index paths—for example, `GO_TO_DASHBOARDS` resolves to `/objects/dashboards` when an active `dashboard` object exists—and hard-coded workspace shortcuts such as workflows, runs, settings, and AI chat remain directly bound to their server routes.

The drawer-header integration point remains unchanged in this group. The existing Search button retains its position as the first header action at x=162 (drawer geometry parity evidence), wired through the same `command-menu` signal handled by the Command Menu component. The new second header action provides sidebar collapse/expand rather than invoking the Command Menu; no command-menu logic change occurred. Only the sibling drawer-header button and surrounding flex container were extended, keeping the existing command-menu trigger and first-position behavior current alongside the new content-port residuals documented in UI_PARITY.md.

## Project Structure
The Command Menu owns both logic and UI inside the Nudge frontend app, while CSS and test tooling live as supporting assets.

```mermaid
graph TB
    App["front-app component<br/>CommandMenu"]
    LayoutDrawer["front-app drawer header<br/>Search + Collapse actions"]
    Context["front_core::access_context::CommandMenuContext"]
    Metadata["workspace metadata cache"]
    ItemsQuery["load_command_menu_items"]
    Search["load_search_records"]
    Hotkey["hotkeys module"]
    Panel["command-menu.css"]
    HTML["index.html stylesheet import"]
    CaptureTool["capture-command-menu.mjs"]
    ProbeTool["probe-cmd.mjs"]
    CmdItemsProbe["reference-command-menu-items-probe.py"]
    ShellE2E["shell-conditional-availability-e2e.mjs"]
    ReferenceCapture["command-menu-reference.json"]
    AfterCapture["command-menu-nudge-after.json"]
    PortItems["port-command-menu-items.json"]
    ReferenceItems["reference-command-menu-items.json"]
    AvailSummary["shell-conditional-availability-summary.json"]

    LayoutDrawer -. sends "command-menu" .-> App
    App --> Context
    App --> Metadata
    App --> ItemsQuery
    App --> Search
    App --> Hotkey
    App -. renders .-> Panel
    HTML -. imports .-> Panel
    CaptureTool --> ReferenceCapture
    ProbeTool --> AfterCapture
    CmdItemsProbe --> PortItems
    CmdItemsProbe --> ReferenceItems
    ShellE2E --> AvailSummary
```

**Diagram sources**
- [layout.rs:278-L284](file://rust/crates/front-app/src/layout.rs#L278-L284)
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)
- [command-menu.css:1-L25](file://rust/crates/front-app/assets/command-menu.css#L1-L25)
- [index.html:50-L104](file://rust/crates/front-app/index.html#L50-L104)
- [capture-command-menu.mjs:1-L23](file://rust/tools/capture-command-menu.mjs#L1-L23)
- [probe-cmd.mjs:1-L20](file://rust/tools/probe-cmd.mjs#L1-L20)
- [reference-command-menu-items-probe.py:1-L32](file://rust/tools/reference-command-menu-items-probe.py#L1-L32)
- [shell-conditional-availability-e2e.mjs:1-L40](file://rust/tools/shell-conditional-availability-e2e.mjs#L1-L40)

**Section sources**
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [index.html:50-L104](file://rust/crates/front-app/index.html#L50-L104)

## Core Components
- `CommandMenu` component: entry point for the overlay portal, global hotkey listeners, panel lifecycle, state, keyboard handling, metadata loading, result search, filter popup control, and DOM list rendering.
- `MenuItem` struct: lightweight rendered row carrying identifier, title, subtitle, route, icon, optional image URL, hotkey, section, and optional record context.
- `MenuSection` struct: group label plus ordered item tuples preserving source index so section ordering can be applied after all items are collected.
- `CommandMenuContext`: current page type, owning object metadata identity, selected record IDs, side-panel presence, and optional page-layout ID used by conditional evaluation.
- Keyboard handler: opens via Meta Key K or Control Key K, or slash when the menu is closed and the target is not an editable element; manages open/close behavior.
- Filter UI: button toggling a positioned popup listing active, channel-unconstrained, and searchable-or-visible-on-demand objects, with its own client-side search input.

**Section sources**
- [command_menu.rs:61-L100](file://rust/crates/front-app/src/command_menu.rs#L61-L100)
- [command_menu.rs:500-L875](file://rust/crates/front-app/src/command_menu.rs#L500-L875)
- [command_menu.rs:1082-L1591](file://rust/crates/front-app/src/command_menu.rs#L1082-L1591)

## Architecture Overview
The component composes five data sources during its lifecycle:

1. Workspace metadata load provides active objects, permissions, and configuration flags.
2. Command menu items are loaded from metadata through a dedicated GraphQL query.
3. `context_for_path` derives page type, object identity, and selected-record identity from the current router path.
4. Item availability filters use both inclusion rules and JSON-expression evaluation.
5. Record searches run independently with a debounced query over active searchable objects.

```mermaid
flowchart TD
    Open["CommandMenu opened"] --> LoadMeta["Load workspace metadata"]
    LoadMeta --> LoadItems["Load command menu items"]
    Open --> BuildCtx["Build CommandMenuContext from route"]
    BuildCtx --> EvalCtx["Build evaluation context"]
    Open --> CollectCmds["Collect pinned & normal commands"]
    CollectedItemsFiltered["Commands filtered by query"] -->|append| AllItems["All candidate items"]
    SearchStarted["Debounced record search"] --> SearchResult["SearchRecord edges"]
    SearchResult --> RecordItems["Record MenuItem candidates"]
    RecordItems --> AllItems
    AllItems --> Sections["Group into Results, Commands, Create, Objects, Workspace"]
    Sections --> Render["Portal overlay + listbox rendering"]
```

**Diagram sources**
- [command_menu.rs:201-L453](file://rust/crates/front-app/src/command_menu.rs#L201-L453)
- [command_menu.rs:875-L965](file://rust/crates/front-app/src/command_menu.rs#L875-L965)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)

**Section sources**
- [command_menu.rs:201-L453](file://rust/crates/front-app/src/command_menu.rs#L201-L453)
- [command_menu.rs:900-L965](file://rust/crates/front-app/src/command_menu.rs#L900-L965)

## Detailed Component Analysis

### CommandMenuContext model
`CommandMenuContext` represents where the user currently is when they open the menu:

| Field | Meaning | Validation / Behavior |
|---|---|---|
| `page_type` | `Index`, `Record`, `Settings`, or `Standalone` | Determined from URL segments `/objects/{plural}`, `/object/{singular}/{id}`, `/settings`, or anything else. |
| `object_metadata_id` | Object id if matching an object name path segment | Matches `name_plural` or `name_singular`. |
| `core_object_name` | Object singular name used as a fallback owner | Used when looking up full object metadata later. |
| `selected_record_ids` | One selected record id under `/object/{singular}/{id}` | Empty for index and settings pages. |
| `is_in_side_panel` | True when the path has more than two segments under `/objects/{plural}/...` | Reflects whether the view is displayed inside a side panel rather than the main plane. |
| `page_layout_id` | Reserved but currently always `None` | Included only for expression compatibility. |

This context powers `command_menu_evaluation_context`, which exposes page type, side-panel state, selected records, feature flags, permission flags, the target object shape, labels, and related fields to conditional expressions.

```mermaid
classDiagram
    class CommandMenuContext {
        +page_type
        +object_metadata_id
        +core_object_name
        +selected_record_ids
        +page_layout_id
        +is_in_side_panel
    }

    class PageType {
        <<enum>>
        Index
        Record
        Settings
        Standalone
    }

    class EvaluationContext {
        +pageType
        +isSelectedRecords
        +featureFlags
        +permissionFlags
        +objectMetadataLabel
        +objectMetadataItem
        +targetObjectPermissions
    }

    CommandMenuContext --> PageType : "maps to"
    CommandMenuContext --> EvaluationContext : "produces"
```

**Diagram sources**
- [command_menu.rs:100-L165](file://rust/crates/front-app/src/command_menu.rs#L100-L165)
- [command_menu.rs:165-L200](file://rust/crates/front-app/src/command_menu.rs#L165-L200)

**Section sources**
- [command_menu.rs:100-L200](file://rust/crates/front-app/src/command_menu.rs#L100-L200)

### Command payload and object-route mapping
Routing decisions come from three layers: navigation payloads, create-new-record payloads, and hardcoded engine key mappings.

| Engine path | Behavior | Example output |
|---|---|---|
| Navigation payload (`NAVIGATION`) | Uses raw `payload.path` when present, otherwise looks up the object by `navigation_target_object_metadata_id`. | Normalized absolute path validated by `safe_navigation_path`. |
| Create-new-record payload | Builds `{object_index}?create={object_singular}`. | For an active object with plural `contacts`, resolves to `/objects/contacts?create=contact`. |
| Built-in keys | Maps legacy keys to object indexes or server-managed routes. | See table below. |

Built-in keys supported by `metadata_command_route`:

| Key | Target | Resolution detail |
|---|---|---|
| `GO_TO_PEOPLE` | People index | Finds the active object whose singular name is `person`. |
| `GO_TO_COMPANIES` | Companies index | Finds the active object whose singular name is `company`. |
| `GO_TO_OPPORTUNITIES` | Opportunities index | Finds the active object whose singular name is `opportunity`. |
| `GO_TO_NOTES` | Notes index | Finds the active object whose singular name is `note`. |
| `GO_TO_TASKS` | Tasks index | Finds the active object whose singular name is `task`. |
| `GO_TO_DASHBOARDS` | Dashboards index | Finds the active object whose singular name is `dashboard`; does not fall back to a hard-coded path. |
| `GO_TO_WORKFLOWS` | Server workflow overview | Hard-coded `/workflows`. |
| `GO_TO_RUNS` | Server workflow runs | Hard-coded `/workflows/runs`. |
| `GO_TO_SETTINGS` | User profile settings | Hard-coded `/settings/profile`. |
| `ASK_AI` or `NEW_AI_CHAT` | Chat interface | Hard-coded `/chat`. |

`object_route` itself produces `/objects/{name_plural}`, which means dashboard routing is resolved through the dashboard object’s configured plural form rather than a fixed string. If no matching object exists, `metadata_command_route` returns `None`; there is no fallback route in the implementation. Tests assert both that `GO_TO_DASHBOARDS` maps to `/objects/dashboards` when an active dashboard object is present and that it resolves to `None` when the dashboard object is missing.

```mermaid
flowchart TD
    Nav["engine_component_key"] --> Kind{"Navigation | Create | Built-in"}
    Nav -->|Navigation| PathOrObject["Use payload.path or object ID lookup"]
    Nav -->|Create| CreateRoute["/objects/{plural}?create={singular}"]
    Nav -->|Built-in| Keys["Map GO_TO_* engine keys"]
    Keys --> Dashboard{"GO_TO_DASHBOARDS?"}
    Dashboard -->|Yes| FindDashboard["Find active object named 'dashboard'"]
    FindDashboard --> ObjRoute["object_route → /objects/{plural}"]
    Dashboard -->|No| OtherKeys["Other GO_TO or server route"]
    PathOrObject --> SafePath["safe_navigation_path(...)"]
    SafePath --> Result["Normalized absolute path"]
    ObjRoute --> Result
    CreateRoute --> Result
    OtherKeys --> Result
```

**Diagram sources**
- [command_menu.rs:201-L224](file://rust/crates/front-app/src/command_menu.rs#L201-L224)
- [command_menu.rs:245-L272](file://rust/crates/front-app/src/command_menu.rs#L245-L272)

**Section sources**
- [command_menu.rs:201-L224](file://rust/crates/front-app/src/command_menu.rs#L201-L224)
- [command_menu.rs:245-L272](file://rust/crates/front-app/src/command_menu.rs#L245-L272)
- [command_menu.rs:1412-L1446](file://rust/crates/front-app/src/command_menu.rs#L1412-L1446)

### Item evaluation and section ordering
The `command_items` function builds non-record commands in this order:

1. Pinned metadata commands sorted by pinning, position, then id.
2. Creatable objects sorted by plural label.
3. Navigable objects sorted by plural label.
4. Hardcoded workspace entries for Workflows, AI chat, and Settings.
5. Final filtering against the lowercased query across title, subtitle, and href.

After these groups are assembled, `section_items` groups them again by section label so that the final display order is driven by each item’s `section`, not by collection order. Records always produce the `Results` section because their `record_object` and `record_id` fields identify them as searchable rows.

Key correctness properties:

- Duplicates are rejected using a composite key of `href` and lowercased title.
- Empty titles are skipped.
- Conditional availability uses `evaluate_conditional_availability_expression` against the evaluation context produced from `CommandMenuContext`.
- Only items accepted by `context.includes(item)` proceed to condition evaluation.
- Pinned items appear first relative to unpinned items within their own evaluation stage, before sections are applied.

```mermaid
flowchart TD
    Start["metadata_items"] --> IncludeCheck["context.includes(...)"]
    IncludeCheck --> ExprEval["Evaluate conditional_availability_expression"]
    ExprEval --> Sorted["Sort by pinned → position → id"]
    Sorted --> Routes["Resolve metadata routes"]
    Routes --> Deduplicate["Deduplicate by href+title"]
    Deduplicate --> CreateObjects["Create creatable objects"]
    CreateObjects --> SortPluralA["Sort by label_plural"]
    SortPluralA --> NavigateObjects["Navigate active non-remote non-system objects"]
    NavigateObjects --> SortPluralB["Sort by label_plural"]
    SortPluralB --> WorkspaceEntries["Hardcoded workspace entries"]
    WorkspaceEntries --> QueryFilter["matches_query(title/subtitle/href)"]
    QueryFilter --> SectionGroup["section_items"]
    SectionGroup --> Order["Results before grouped metadata create/navigate/workspace"]
```

**Diagram sources**
- [command_menu.rs:201-L245](file://rust/crates/front-app/src/command_menu.rs#L201-L245)
- [command_menu.rs:380-L453](file://rust/crates/front-app/src/command_menu.rs#L380-L453)
- [command_menu.rs:462-L475](file://rust/crates/front-app/src/command_menu.rs#L462-L475)

**Section sources**
- [command_menu.rs:201-L453](file://rust/crates/front-app/src/command_menu.rs#L201-L453)
- [command_menu.rs:462-L475](file://rust/crates/front-app/src/command_menu.rs#L462-L475)

### Searchable object filtering
`searchable_objects` selects objects where:

| Condition | Value | Purpose |
|---|---|---|
| `is_active` | true | Hide inactive objects. |
| `!is_remote` | true | Exclude remote tables. |
| `!is_system` | true | Exclude system objects. |
| `is_searchable` | true | Restrict to backend-provided searchable objects. |

The result is sorted by `label_plural`, making the “All objects” and filter option lists stable and locale-compatible at the Rust level (Unicode-aware string comparison).

When a search runs:

- If no filter is selected, all searchable object surnames are included.
- When a filter is selected, only that object’s singular name is included.
- The query is sent through `load_search_records` with a maximum limit and explicit inclusion set.

```mermaid
flowchart TD
    Objects["Workspace objects"] --> FilterActive["is_active"]
    FilterActive --> Remote["!is_remote"]
    Remote --> System["!is_system"]
    System --> Searchable["is_searchable"]
    Searchable --> Plural["Sort by label_plural"]
    ActiveSelected{"Any filter?"}
    Plural --> ActiveSelected
    ActiveSelected -->|No| IncludedAll["Include all searchable names"]
    ActiveSelected -->|Yes| IncludedOne["Include single object name"]
```

**Diagram sources**
- [command_menu.rs:440-L453](file://rust/crates/front-app/src/command_menu.rs#L440-L453)
- [command_menu.rs:907-L930](file://rust/crates/front-app/src/command_menu.rs#L907-L930)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)

**Section sources**
- [command_menu.rs:440-L453](file://rust/crates/front-app/src/command_menu.rs#L440-L453)
- [command_menu.rs:907-L965](file://rust/crates/front-app/src/command_menu.rs#L907-L965)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)

### Drawer header integration: unchanged command-menu trigger
This group does not modify the Command Menu component. The drawer header adds a sibling collapse/expand button next to the existing Search button; the Command Menu trigger is identical.

Evidence:

- Drawer geometry parity captures for Twenty 2.61.0 on read-only surfaces report **header actions at x=162 w=50, two 24×24 buttons (r=16, icon 14)**: `Search` at x=162 followed by the second action.
- Port after-patch measurements record **x=188 w=24, one 24×24**, meaning the collapsed-state baseline measured previously had fewer actions; the updated header cluster is aligned beside Search.
- The command-menu evidence also records the first header element at **x=162**.
- The header wiring uses the existing `command-menu` signal, so the command menu’s own open handler continues to be activated by that first button rather than by the new collapse action.

Therefore, documentation should retain the command-menu trigger semantics exactly: the first header action opens the Command Menu; the new second action controls sidebar collapse/expand separately. No ownership of the collapse toggle belongs in this Command Menu page.

```mermaid
flowchart LR
    DrawerHeader["Drawer header band\nx=0..220"] --> SearchBtn["Search button\nx≈162\nwires command-menu signal"]
    DrawerHeader --> CollapseBtn["Collapse/expand button\nnew sibling action"]
    SearchBtn --> CmdMenu["CommandMenu overlay"]
    CollapseBtn -. separate behavior .-> Sidebar
```

**Diagram sources**
- [UI_PARITY.md:1999-L2001](file://rust/UI_PARITY.md#L1999-L2001)
- [UI_PARITY.md:1923-L1940](file://rust/UI_PARITY.md#L1923-L1940)

**Section sources**
- [UI_PARITY.md:1923-L1940](file://rust/UI_PARITY.md#L1923-L1940)
- [UI_PARITY.md:1999-L2001](file://rust/UI_PARITY.md#L1999-L2001)

### Structured object filter popup
The most visible UI change in this update is the rewritten filter popup exposed when the user clicks the filter button in the command menu header. It now matches the reference popup layout and semantic tree.

#### Filtering pipeline
The new filter dropdown shows `object_filter_options(objects, show_hidden)`, which applies three layers:

| Filter layer | Rule | Result |
|---|---|---|
| Active | `object.is_active` | Only active objects appear. |
| Visibility toggle | `show_hidden || object.is_searchable` | Searching for visible objects excludes hidden ones unless the eye toggle is enabled. |
| Channel-constrained exclusion | `name_singular ∉ CHANNEL_VISIBILITY_CONSTRAINED_OBJECTS` | Blocks `blocklist`, `message`, `messageThread`, `messageParticipant`, `messageChannelMessageAssociation`, `messageChannelMessageAssociationMessageFolder`, `messageThreadSubscriber`, `calendarEvent`, `calendarChannelEventAssociation`, and `calendarEventParticipant`. |

The final list is sorted by `label_singular`, unlike the searchable-object search list, which sorts by `label_plural`.

#### Popup elements and roles
The rendered popup contains:

| Element | Attribute / class | Role |
|---|---|---|
| Container | `#command-menu-filter-popup` | `role="dialog"` |
| Header | `.command-menu-filter-header` | Plain label “Object” |
| Search container | `.command-menu-filter-search-container` | Row wrapping the search input |
| Search input | `.command-menu-filter-search` | Local client-side filtering by `label_plural.contains(query)` |
| Separator | `.command-menu-filter-separator` | Present twice; horizontal divider |
| Options group | `.command-menu-filter-section` with `role="group"` | Selectable objects and all-objects row |
| All-objects row | `.command-menu-filter-option` with `data-selected=""` when none selected | Uses cube/circle-like all-objects icon |
| Object rows | `.command-menu-filter-option` with dynamic `.command-menu-dynamic-icon` and `.command-menu-filter-label` | Selected when `filter_object` equals the object’s singular name |
| Show-hidden control | `.command-menu-filter-row` containing `.command-menu-filter-switch` | Switch role with `.command-menu-filter-switch-thumb` |

#### Selection and focus behavior
Selection is no longer expressed as a `.selected` CSS class on filter option buttons. Instead, buttons receive `data-selected=""` when they represent the currently selected filter value. This gives the CSS rule `.command-menu-filter-option[data-selected]` authority over background highlight.

The all-objects choice maps to `None::<String>` in `filter_object`, while each object maps to its singular name. Clicking either clears the popup immediately.

The search input does not narrow the database query; it narrows the already-filtered Rust list. The memoized `filter_options` computes object options and then performs client-side `label_plural.to_lowercase().contains(&needle)` before mapping each option to its singular name, plural label, and dynamically colored SVG icon.

After the popup opens, a scoped effect waits for one animation frame and focuses the filter input. Closing logic adds a `mousedown` listener on the document: clicks are ignored when the target is inside `#command-menu-filter-popup` or inside the anchor/filter button with `aria-label="Filter by object type"`; otherwise the popup closes.

```mermaid
flowchart TD
    ClickFilter["Click Filter button"] --> OpenPopup["Open filter popup"]
    OpenPopup --> FocusInput["Focus filter search input"]
    TypeInFilter["User types in search"] --> ClientNarrow["Client-side contains on label_plural"]
    ClientNarrow --> OptionList["Rendered option list"]
    ShowHidden["Toggle show-hidden switch"] --> RebuildOptions["Recompute object_filter_options"]
    RebuildOptions --> Exclusion["Remove channel-constrained types"]
    Exclusion --> Visible["Keep active + (is_searchable OR show_hidden)"]
    Visible --> SingularSort["Sort by label_singular"]
    SingularSort --> OptionList
    SelectRow["Select option/all-objects"] --> SetFilter["Set filter_object"]
    SetFilter --> ClosePopup["Close popup"]
    BlurOutside["mousedown outside popup and anchor"] --> ClosePopup
```

**Diagram sources**
- [command_menu.rs:725-L875](file://rust/crates/front-app/src/command_menu.rs#L725-L875)
- [command_menu.rs:875-L946](file://rust/crates/front-app/src/command_menu.rs#L875-L946)
- [command_menu.rs:1123-L1244](file://rust/crates/front-app/src/command_menu.rs#L1123-L1244)
- [command-menu.css:10-L25](file://rust/crates/front-app/assets/command-menu.css#L10-L25)

**Section sources**
- [command_menu.rs:475-L530](file://rust/crates/front-app/src/command_menu.rs#L475-L530)
- [command_menu.rs:531-L650](file://rust/crates/front-app/src/command_menu.rs#L531-L650)
- [command_menu.rs:725-L946](file://rust/crates/front-app/src/command_menu.rs#L725-L946)
- [command_menu.rs:1123-L1244](file://rust/crates/front-app/src/command_menu.rs#L1123-L1244)
- [command-menu.css:10-L25](file://rust/crates/front-app/assets/command-menu.css#L10-L25)

### Icon color and dynamic icons
Dynamic icons come from two different code paths:

- **Filter options:** Each object gets `object_filter_icon(object)`, which calls `front_ui::icons::color::object_icon_color(name_singular, object.color, object.is_system)` and renders the object’s primary icon definition with `IconStroke::Sm`.
- **All-objects option:** Uses `all_objects_icon()`, which renders a cube icon definition sized for 16 px.
- **Check mark and show-hidden eye:** Both use helper builders backed by `icon_def("check")` and `icon_def("eye")`.
- **Normal command items:** Non-record rows render static SVG icons or record images; records may also use an avatar instead of a plain icon.

These helpers make filter selections visually consistent with the object catalog while keeping the popup self-contained in the command menu component.

```mermaid
flowchart TD
    ObjectMeta["ObjectMetadata"] --> ObjectColor["object_icon_color(name, color, is_system)"]
    ObjectMeta --> IconDef["icon_def(object.icon)"]
    ObjectColor --> SmRender["render_icon(16px, Sm, computed color)"]
    IconDef --> MaybeFallback["or_else(file icon)"]
    AllObjects["ALL_OBJECTS_LABEL"] --> CubeRender["render_icon(cube, 16px, gray)"]
    SmRender --> DynamicSpan[".command-menu-dynamic-icon inner_html"]
    CubeRender --> DynamicSpan
```

**Diagram sources**
- [command_menu.rs:496-L530](file://rust/crates/front-app/src/command_menu.rs#L496-L530)
- [command_menu.rs:1158-L1244](file://rust/crates/front-app/src/command_menu.rs#L1158-L1244)

**Section sources**
- [command_menu.rs:475-L530](file://rust/crates/front-app/src/command_menu.rs#L475-L530)
- [command_menu.rs:1123-L1244](file://rust/crates/front-app/src/command_menu.rs#L1123-L1244)

### Record avatar shapes
Record rows render an avatar using the record’s `record_object` singular name:

| Record type | Avatar shape | Implementation detail |
|---|---|---|
| `person` | Circle | Special case in `avatar_shape_for_object`. |
| `workspaceMember` | Circle | Alias variant included explicitly. |
| `workspace_member` | Circle | Alternate snake-case alias handled for compatibility. |
| All other objects | Square | Default branch returns square. |

If the record also supplies an image URL, the code path renders `<img>` instead of the avatar. The `record_menu_item` builder assigns known icons for `person`, `company`, `opportunity`, `task`, and `note`, falling back to a generic file icon.

```mermaid
flowchart TD
    RecordItem["SearchRecord edge"] --> ValidId{"Has non-empty record_id"}
    ValidId -->|No| Skip["Skip record item"]
    ValidId -->|Yes| Shape["Map singular name to avatar_shape_for_object"]
    Shape --> HasImage{"Has non-empty image_url"}
    HasImage -->|Yes| ImgRow["Render <img> avatar"]
    HasImage -->|No| AvatarRow["Render Avatar with circle or square shape"]
    AvatarRow --> IconMap["Choose icon for person/company/opportunity/task/note"]
```

**Diagram sources**
- [command_menu.rs:397-L438](file://rust/crates/front-app/src/command_menu.rs#L397-L438)
- [command_menu.rs:455-L460](file://rust/crates/front-app/src/command_menu.rs#L455-L460)
- [command_menu.rs:1445-L1477](file://rust/crates/front-app/src/command_menu.rs#L1445-L1477)

**Section sources**
- [command_menu.rs:397-L460](file://rust/crates/front-app/src/command_menu.rs#L397-L460)
- [command_menu.rs:1445-L1509](file://rust/crates/front-app/src/command_menu.rs#L1445-L1509)

### Safe navigation path validation
Navigation targets originating from command payloads go through `safe_navigation_path`, which accepts only values satisfying:

| Check | Behavior |
|---|---|
| Starts with `/` | Rejects relative paths without a leading slash. |
| Does not start with `//` | Rejects protocol-relative URLs. |
| Contains no backslash | Blocks common path-injection patterns. |
| Contains no control characters | Prevents embedded control codes. |

Built-in engine keys support:

- Navigation payloads (`path`).
- Fallback object lookup when payload path is missing.
- Creation route for the current context object.
- Mapped legacy actions such as `GO_TO_PEOPLE`, `GO_TO_OPPORTUNITIES`, `GO_TO_DASHBOARDS`, workflow/dashboard/settings/chat routes.
- Explicitly empty routes are rejected after mapping.

```mermaid
flowchart TD
    Input["item.payload.path"] --> Slash{"Starts with '/'"}
    Slash -->|No| Reject["Return None"]
    Slash --> DoubleSlash{"Does NOT start with '//'"}
    DoubleSlash -->|No| Reject
    DoubleSlash --> NoBackslash{"Contains no backslash"}
    NoBackslash -->|No| Reject
    NoBackslash --> NoControl{"Contains no control character"}
    NoControl -->|No| Reject
    NoControl --> Safe["Return safe normalized path"]
```

**Diagram sources**
- [command_menu.rs:213-L220](file://rust/crates/front-app/src/command_menu.rs#L213-L220)
- [command_menu.rs:220-L278](file://rust/crates/front-app/src/command_menu.rs#L220-L278)

**Section sources**
- [command_menu.rs:201-L278](file://rust/crates/front-app/src/command_menu.rs#L201-L278)

### Hotkey modifier matching
Two layers exist:

1. **Global hotkey opening:** Meta Key K or Control Key K opens the overlay, unless the event target is an editable input, textarea, select, or content-editable element. Slash opens the menu when it is closed and the target is not editable.
2. **Per-item hotkey execution:** Keys like `mod+a` map to either Control or Meta depending on platform conventions. Other modifiers must match exactly.

The per-item matcher splits `+`-separated tokens and treats `mod` as Ctrl OR Meta. Known modifier aliases include `ctrl`, `control`, `meta`, `cmd`, `command`, `super`, `mod`, `shift`, `alt`, and `option`. An asterisk alternate supports wildcard matching at the HotkeySpec parser layer used elsewhere, while per-command matching requires an actual key token.

The component stores matched metadata commands and immediately navigates when one matches outside the open overlay.

```mermaid
flowchart TD
    KeyDown["KeyboardEvent received"] --> EditableTarget{"Editable input/textarea/select/contenteditable?"}
    EditableTarget -->|Yes| Ignore["Ignore global shortcuts"]
    EditableTarget -->|No| OpenKeys{"Key is 'k' with meta or ctrl?"}
    OpenKeys -->|Yes| ToggleOpen["Toggle CommandMenu open"]
    OpenKeys -->|No| SlashKey{"Key is '/' and overlay closed?"}
    SlashKey -->|Yes| OpenMenu["Open overlay"]
    SlashKey -->|No| CloseEscape{"Key is Escape while open?"}
    CloseEscape -->|Yes| ManageClose["Clear query, close filter, or close menu"]
    CloseEscape -->|No| CmdHotkeys["Match command hotkey"]
    CmdHotkeys --> ModAlias{"Token contains 'mod'?"}
    ModAlias -->|Yes| PlatformMod["Treat mod as Ctrl or Meta"]
    ModAlias -->|No| ExactMods["Exact modifier match"]
    PlatformMod --> MatchKey["Compare normalized key"]
    ExactMods --> MatchKey
    MatchKey --> Navigate["Prevent default and navigate"]
```

**Diagram sources**
- [command_menu.rs:530-L650](file://rust/crates/front-app/src/command_menu.rs#L530-L650)
- [command_menu.rs:650-L695](file://rust/crates/front-app/src/command_menu.rs#L650-L695)
- [hotkeys.rs:1-L100](file://rust/crates/front-app/src/hotkeys.rs#L1-L100)

**Section sources**
- [command_menu.rs:650-L725](file://rust/crates/front-app/src/command_menu.rs#L650-L725)
- [hotkeys.rs:1-L120](file://rust/crates/front-app/src/hotkeys.rs#L1-L120)

### Portal, accessibility, and focus management
Rendering occurs inside a Leptos `Portal`. On open, the component:

- Tracks mounted state separately from animation-entered state.
- Pushes itself onto the overlay stack.
- Acquires scroll locking.
- Hides the modal background around the panel when available.
- Focuses the search input after animation frames have settled.
- Saves the previous active element and restores focus when the overlay closes.

The overlay trap handles:

- Click-to-close backdrop.
- Tab focus cycling among visible focusable elements.
- Arrow Up/Down selection.
- Enter to execute.
- Escape to clear query, close filter, or close overlay.
- Listbox ARIA attributes: `role="listbox"`, `role="group"`, `aria-label`, `role="option"`, and dynamic `aria-selected`.

**Section sources**
- [command_menu.rs:500-L650](file://rust/crates/front-app/src/command_menu.rs#L500-L650)
- [command_menu.rs:1485-L1591](file://rust/crates/front-app/src/command_menu.rs#L1485-L1591)

### Four captured UI states
The parity capture and probe tools exercise the following documented states:

| State | What the capture verifies | Evidence location |
|---|---|---|
| Default | Overlay opens with input placeholder, header buttons, zero or initial cached items, and no record search running. | `command-menu-reference.json` panel/input/header/item captures. |
| Filtered | Filter button expands a popup with an “Object” header, selectable “All objects” row, searchable object options, and selected styling based on `data-selected`. | `command-menu-reference.json` and `command-menu-nudge-after.json` filter popup fields. |
| Typed query | Input text triggers a debounced search, shows “Searching records...” status, and progressively populates `Results`. | `command-menu-reference.json` items/headers/texts and probe outputs. |
| Results | Returned records render with proper avatars, titles, subtitles, icons or images, section headers, and footer hints captured by probe scripts. | Parity JSON item arrays and recorded row rectangles/styled descendants. |

`capture-command-menu.mjs` spawns Chrome with devtools, navigates to a route, opens the panel through scripted interactions, captures computed styles, items, sections, footer hints, backdrop, tokens, and a chain of ancestor nodes. `probe-cmd.mjs` automates login when needed, tries multiple openers (`button[aria-label*="earch"]`, `Meta+K`, `Ctrl+K`), prints state snapshots, and emits screenshots and JSON for parity validation.

**Section sources**
- [capture-command-menu.mjs:1-L117](file://rust/tools/capture-command-menu.mjs#L1-L117)
- [probe-cmd.mjs:1-L121](file://rust/tools/probe-cmd.mjs#L1-L121)
- [command-menu-reference.json:24-L133](file://rust/parity/ui/command-menu-reference.json#L24-L133)
- [command-menu-nudge-after.json](file://rust/parity/ui/command-menu-nudge-after.json)

### Updated CSS selectors and input layout
The stylesheet defines both command-menu-wide layout rules and the complete filter popup layout.

| Selector | Intended purpose |
|---|---|
| `.command-menu-panel` | Fixed 400 px width panel container with no shadow. |
| `.command-menu-search` | Header input row layout with relative positioning for the popup and shared gap. |
| `.command-menu-input` | Full-width searchable input with automatic height, zero padding, and design-token font size. |
| `.command-menu-filter` | 24×24 filter toggle button with hover style. |
| `.command-menu-filter-popup` | Positioned absolute dropdown spanning 200 px wide with vertical scrolling. |
| `.command-menu-filter-header` | Popup heading showing “Object”. |
| `.command-menu-filter-search-container` | Padding area for the inner search input row. |
| `.command-menu-filter-search` | Transparent input whose height and spacing are derived from the container and design tokens. |
| `.command-menu-filter-separator` | Thin horizontal divider separating option groups. |
| `.command-menu-filter-section` | Flex column holding selectable rows or the show-hidden row. |
| `.command-menu-filter-option` | Selectable object row, highlighted on hover or `[data-selected]`. |
| `.command-menu-filter-tile` and `.command-menu-filter-icon` | 16 px inline flex icon containers. |
| `.command-menu-filter-label` | Label text that ellipsizes when too long. |
| `.command-menu-filter-check` | Inline check icon next to the selected option. |
| `.command-menu-filter-row` | Pill-style row for “Show hidden objects” with its label and switch. |
| `.command-menu-filter-switch` | Pill switch with rounded radius, colored when `aria-checked="true"`. |
| `.command-menu-filter-switch-thumb` | Circular knob whose transform shifts 12 px on selection. |
| `.command-menu-section-label` | Section headings including “Results” and “Commands”, styled with a small font and light color. |

Important behavioral selector changes:

- Option selection state is expressed as `.command-menu-filter-option[data-selected]` rather than a standalone `.selected` class.
- The all-objects option is present alongside regular object options and shares the same clickable row structure.
- Dynamic SVG icons are injected through `.command-menu-dynamic-icon` with inner HTML.
- The show-hidden control is a button with `role="switch"` and `aria-checked`, styled via the thumb transform transition.
- The top-level panel still has no box shadow, and section/list item spacing remains token-driven.

**Section sources**
- [command-menu.css:1-L34](file://rust/crates/front-app/assets/command-menu.css#L1-L34)
- [command_menu.rs:1242-L1244](file://rust/crates/front-app/src/command_menu.rs#L1242-L1244)

### Browser evidence for Twenty 2.61.0 reference and port residuals (sections 136–140)
The twenty-sixth November 2026 measurement compares the Twenty 2.61.0 command menu against Nudge before and after the port patch. The reference surface is served from port 3001 at `/objects/people`, while the port surface is served by the Trunk dist on port 3118, seeded with the parity workspace’s “Acme Corp” and “Initech” fixtures. The Twenty implementation separates the `CommandMenuDisplay` page from the search page, whereas the port merges them into one list, so the measured target for the merged Nudge surface is the referenced Search-page geometry.

The parity artifacts involved are:

| Artifact | Surface | Measured facets |
|---|---|---|
| `rust/parity/ui/command-menu-reference-default.json` | Twenty reference default state | Panel rect, input rect, header bar, header buttons, dock, and default DOM/JSON state. |
| `rust/parity/ui/command-menu-reference-typed.json` | Twenty reference typed state | Same surface but with `acme` typed into the input, triggering the reference debounced search and `Results` section output. |
| `rust/parity/ui/command-menu-reference-filter.json` | Twenty reference filter popup | 200 px popup rect, “Object” header row, 32 px rows, 12 px border radius, object icons, selection checks, and “Show hidden objects”. |
| `rust/parity/ui/command-menu-nudge-after.json` | Port after patch default/filtered state | Panel size adjusted, shadow cleared, gap and header colors aligned, filter popup introduced with reference row shape. |
| `rust/UI_PARITY.md` | Summary table and residual ledger | Node diff, open-item explanations, and trace references between harness output and code. |

The central differences resolved by the patch:

| Facet | Twenty reference | Port before patch | Port after patch |
|---|---|---|---|
| Panel | 400 px docked, position static, no shadow | 500 px fixed, strong box-shadow | 400 px, shadow cleared |
| Header | 48 px, gap 16 px, bg p3 .988, border-bottom p3 .922, padding 0 8px | 48 px, gap 4 px | gap 16 px, colors sourced from shared tokens |
| Input | 13 px text height at x 1049, no leading icon, height 16 px | 15.99 px at x 971 behind an 18 px search icon, height 32 px | 13 px text height at x 1049, height 16 px, no leading icon |
| Right cluster | Funnel + expand + close | Close only | Filter (24 px) + close; expand still missing |
| Section heading | “Results” 11.05 px / 600 / p3 .702, padding 8 4 4, y 56 h 26 | “Commands” 11.96 px / 600 / .6, padding 8 10 4 | “Results” first, 11.05 px / .702, 8 4 4, y 56 h 26 |
| Row pitch | 32 px rows, 2 px gap | 32 px pitch, no gap | 32 px pitch preserved |
| Record avatars | Letter chip 16 px fs 12, circle for person, 4 px square for company/note, colorSeed=recordId | Object icon | `Avatar` with `colorSeed=recordId` and correct circle/square mapping |
| Search execution | Runs on empty input (recents), 300 ms debounce | Requires length ≥ 2, 200 ms | Empty-query recents, 300 ms |
| Search wire | Limit 30, filter `{}`, included derived from searchable objects | Included/filter null | Limit 30, filter `{}`, derived included |
| Backdrop/footer | None | None | Unchanged |
| Object filter | 200 px popup, “Object”, search, separator, 32 px rows, “Show hidden objects” | Absent | Introduced; same row shape and controls, but the underlying object set differs from Twenty due to fixture metadata. |

The parity capture `command-menu-nudge-after.json` confirms the updated search input measures 16 px tall at x=1049 with a 13 px font size and no leading search icon, while the first section heading reads “Results” at 11.05 px font size with a 56 px top coordinate. Section headings remain generated by `.command-menu-section-label` and are validated throughout both typed and filtered states, where “Results” leads and “Commands” follows in later groups.

The residual checklist records eight open items. The most relevant to this page are:

1. The search document variable selector does not declare `__typename`; owned by `query_builder.rs`.
2. The merged surface cannot reproduce the full reference section taxonomy because the shared `CommandMenuItem` DTO lacks a `section` field.
3. The included searchable object list sorts by plural label, while the reference preserves readable-object order; the object-count difference also traces to the parity fixture rather than client logic.
4. Motion and mobile placement remain outside ownership of `style.css`.
5. The header right cluster still lacks the reference expand button. The filter popup now carries the reference row shape (32 px rows, 12 px radius, object icons, selection checks, hidden toggle, auto-focused search box), but the switch is implemented manually rather than with the reference popover control, and its object list reflects the port fixture rather than Twenty’s larger set — observable in `command-menu-nudge-after-filter.json` compared with `command-menu-reference-filter.json`.
6. Task and note selection navigates on the port, whereas the reference opens those objects in the side panel.
7. The input box height is now consistent with the parity measurement, measuring 16 px; the earlier residual is addressed by switching from a fixed pixel height to `height: auto` with zero padding.
8. Port metadata stores `company.name` as TEXT where the reference uses FULL_NAME, requiring a metadata-plane seed adjustment outside this lane.

The remaining deviations should therefore be treated as tracked parity work rather than unexplained regressions. They include motion animations, mobile viewport overrides, the missing expand button, the manual switch implementation, the port-specific command routing for task/note records, and fixture/metadata differences between the Twenty reference seed and the Nudge parity seed.

**Section sources**
- [UI_PARITY.md:1725-L1779](file://rust/UI_PARITY.md#L1725-L1779)
- [command-menu-reference-filter.json:1-L120](file://rust/parity/ui/command-menu-reference-filter.json#L1-L120)
- [command-menu-reference-default.json:1-L120](file://rust/parity/ui/command-menu-reference-default.json#L1-L120)
- [command-menu-reference-typed.json:1-L120](file://rust/parity/ui/command-menu-reference-typed.json#L1-L120)
- [command-menu-nudge-after.json:1-L120](file://rust/parity/ui/command-menu-nudge-after.json#L1-L120)
- [command-menu-nudge-after.json:185-L214](file://rust/parity/ui/command-menu-nudge-after.json#L185-L214)

## Command Menu Test Surface
The Command Menu test surface has been expanded beyond the original UI parity capture and probe scripts to cover backend contract differences and runtime conditional availability. There are now three coordinated verification layers:

| Layer | Tool / artifact | Responsibility |
|---|---|---|
| Command menu wire audit | `reference-command-menu-items-probe.py` → `port-command-menu-items.json`, `reference-command-menu-items.json` | Queries both port and reference backends for the command menu items schema, sample labels, gating fields, expression roots, query status, errors, and gated rows. |
| Conditional availability end-to-end | `shell-conditional-availability-e2e.mjs` → `shell-conditional-availability-port.json`, `shell-conditional-availability-reference.json`, `shell-conditional-availability-summary.json` | Observes real browser traffic while opening the shell root and comparing which conditional items evaluate, request, or appear on the port versus the reference. |
| UI parity state | `capture-command-menu.mjs`, `probe-cmd.mjs`, `command-menu-reference.json`, `command-menu-nudge-after.json` | Covers the default, filtered, typed query, and results overlays. |

### Backend shape probe
`reference-command-menu-items-probe.py` authenticates optionally through refresh tokens, posts GraphQL queries to the configured backend origin, normalizes response shapes as either a direct list or an `edges` connection, counts total and gated items, collects sample labels, extracts expression root tokens, and writes structured JSON.

It intentionally probes five dimensions:

| Query profile | Purpose |
|---|---|
| `reference-shape` | Queries the reference’s read-only API with all fields, including `isSystemSideEffect`. |
| `payload-type` | Confirms the `payload` response shape while retaining conditional expressions. |
| `port-shape` | Uses the port’s paginated `commandMenuItems(paging: { first: 500 }, filter: {})` endpoint and expects edges. |
| `minimal-shape` | Requests just enough fields to verify minimal gateable items. |
| `bare-payload` | Exercises whether the port accepts a bare `payload` selection. |

Expression roots are extracted by splitting quoted expressions on whitespace, taking identifiers starting with a letter, counting unique first-path tokens, and retaining the top 40. Gated items are filtered to those with a non-empty `conditionalAvailabilityExpression`, producing a sample of label, engine key, availability type, activation status, and the trimmed expression.

**Section sources**
- [reference-command-menu-items-probe.py:1-L32](file://rust/tools/reference-command-menu-items-probe.py#L1-L32)
- [reference-command-menu-items-probe.py:33-L88](file://rust/tools/reference-command-menu-items-probe.py#L33-L88)
- [reference-command-menu-items-probe.py:90-L153](file://rust/tools/reference-command-menu-items-probe.py#L90-L153)
- [port-command-menu-items.json:1-L220](file://rust/parity/ui/port-command-menu-items.json#L1-L220)
- [port-command-menu-items.json:221-L460](file://rust/parity/ui/port-command-menu-items.json#L221-L460)

### Port command menu wire audit
The port surface returns a `connection` shape from `Query.commandMenuItems`, with 113 rows and 106 gated on a `conditionalAvailabilityExpression`. Its top expression roots indicate heavy use of `numberOfSelectedRecords`, `permissionFlags`, `targetObjectReadPermissions`, `and/or/not`, page context fields like `pageType` and `isInSidePanel`, soft-delete helpers like `hasAnySoftDeleteFilterOnView`, favorite operations against `favoriteRecordIds`, and boolean literals such as `false` or `true` combined through conditional operators.

Sample commands observed include record-selection behaviors like navigating next/previous, sharing, deleting, restoring, destroying, favoriting, merging, exporting, importing, hiding/showing deleted records, creating views, editing layouts, and saving/cancelling dashboard layouts. The port probe validates that the wire surface actually reaches the port backend and that the frontend’s conditional evaluation machinery receives those expressions even though it has an empty record selection context at startup.

**Section sources**
- [port-command-menu-items.json:221-L460](file://rust/parity/ui/port-command-menu-items.json#L221-L460)
- [shell-conditional-availability-summary.json:1-L55](file://rust/parity/ui/shell-conditional-availability-summary.json#L1-L55)

### Conditional availability e2e probe
`shell-conditional-availability-e2e.mjs` is the runtime parity probe for conditional availability. It launches two sides—reference and port—and distinguishes them through configurable origins, authentication tokens, panels (`[data-side-panel]` for the reference, `.command-menu-panel` for the port), opener labels, and checkbox selectors.

At the browser level, it injects a hook that wraps:

- `window.fetch`
- `XMLHttpRequest.prototype.send`
- `WebSocket` constructor messages

This ensures that both ordinary requests and WebSocket transport frames carrying command menu data are recorded. The hook scans request payloads and responses for terms such as `commandMenuItems`, `conditionalAvailabilityExpression`, and `engineComponentKey`; it walks the JSON graph to locate `edges`, maps node children into a compact representation containing label, engine component key, availability type, conditional expression, activation, pinning, position, hot keys, and page layout ID, and tracks recent HTTP call manifests along with WebSocket frames that look like command menu data.

While opening the shell root, the e2e script:

1. Checks whether a panel is already painted.
2. Attempts clicking text labeled “Command Menu.”
3. Falls back to pressing `k`.
4. Waits for panel rendering.
5. Evaluates a snapshot of row labels, panel text, selection checkboxes, aria-selected nodes, and counters matching the pattern “N record(s) selected”.
6. Verdicts gated items by comparing sanitized node labels to sanitized painted row labels.
7. Writes per-side artifacts (`shell-conditional-availability-port.json`, `shell-conditional-availability-reference.json`) and a shared `shell-conditional-availability-summary.json`.

The summary emitted for this run captures the important parity divergence:

| Surface | Wire nodes | Network calls | Gated items | Menu rows | Key observation |
|---|---:|---:|---:|---:|---|
| Reference | 0 | 46 | 0 | 17 | No gated wire nodes surfaced in this capture; conditional gates are absent from the evaluated result set. |
| Port | 113 | 19 | 106 | 30 | Returns the full metadata wire; 106 out of 113 items carry a conditional availability expression, but only 11 are detected as visible in the menu, mostly settings-related entries. |

The port’s expression root string in the summary includes workspace state fields such as `WORKSPACE`, `INDEX_PAGE`, `SETTINGS_PAGE`, and `RECORD_PAGE`, selection fields such as `selectedRecords`, `numberOfSelectedRecords`, `isSelectAll`, and the selection-aggregation helpers `every`, `everyDefined`, `everyEquals`, `someEquals`, `includesEvery`, `includesNone`, and `noneDefined`, permission and feature flags such as `canAccessFullAdminPanel`, `canChangeVisibility`, `canImpersonate`, `permissionFlags`, and `featureFlags`, domain predicates like `hasAnySoftDeleteFilterOnView`, `isInSidePanel`, `isDashboardPageLayoutInEditMode`, `isLayoutCustomizationModeEnabled`, `isLayoutCustomizationModeEnabled`, and `status` family values including `ACTIVE`, `ARCHIVED`, `CRON`, `DRAFT`, `ENQUEUED`, `FAILED`, `INBOX`, `MANUAL`, `NOT_STARTED`, `PRIVATE`, `RUNNING`, `SCHEDULED`, `SENDING`, `SNOOZED`, and `WEBHOOK`. This breadth explains why the port reports 113 wire nodes and 106 gated items despite the empty evaluation context: the backend supplies many expression-gated commands, and the front-end evaluation context is broad enough to expose page-type, flag, and permission-dependent branches even without records selected.

**Section sources**
- [shell-conditional-availability-e2e.mjs:1-L40](file://rust/tools/shell-conditional-availability-e2e.mjs#L1-L40)
- [shell-conditional-availability-e2e.mjs:41-L120](file://rust/tools/shell-conditional-availability-e2e.mjs#L41-L120)
- [shell-conditional-availability-e2e.mjs:121-L180](file://rust/tools/shell-conditional-availability-e2e.mjs#L121-L180)
- [shell-conditional-availability-summary.json:1-L55](file://rust/parity/ui/shell-conditional-availability-summary.json#L1-L55)

### Backend parity: port succeeds where reference rejects `isSystemSideEffect`
The reference backend parity artifact documents the core contract mismatch for this group. The probe’s `reference-shape` query fails with `Cannot query field "isSystemSideEffect" on type "CommandMenuItem".` Because the reference backend does not expose `isSystemSideEffect`, its gateway rejects that query, and the probe records zero rows, zero gated items, and a GraphQL validation error.

By contrast, the port backend accepts the same request fields and returns a `connection` shape containing 113 items. The probe’s `payload-type` sub-query also succeeds, confirming that the port responds with conditional expressions even where the reference side cannot fulfill the full field selection.

The `port-shape` query itself fails against the reference GraphQL schema because the reference rejects the port-oriented pagination syntax (`paging` and `filter` arguments) and the expected `edges` wrapper. That failure is expected and does not imply that the port’s live runtime failed—it means the probe’s convenience query for reading the reference as if it were the port is incompatible with the reference schema.

| Request target | Response shape | Rows | Gated | Errors | Interpretation |
|---|---|---:|---:|---|---|
| Reference backend, full shape including `isSystemSideEffect` | Error | 0 | 0 | GraphQL validation error | Reference backend rejects the unsupported field. |
| Reference backend, minimal fields | List | 1 | 1 | None | Minimal probe returns the probe-related command gated by `targetObjectReadPermissions.probe`. |
| Port backend, paginated shape | Connection | 113 | 106 | None | Port metadata service exposes many conditional gates. |
| Reference backend, port-shaped query | Error | 0 | 0 | Pagination and `edges` rejected | Schema parity is intentionally broken here and is not proof of a command-missing regression. |

**Section sources**
- [reference-command-menu-items.json:1-L153](file://rust/parity/ui/reference-command-menu-items.json#L1-L153)
- [port-command-menu-items.json:221-L275](file://rust/parity/ui/port-command-menu-items.json#L221-L275)

## Dependency Analysis
The Command Menu depends on several external modules:

```mermaid
graph LR
    CommandMenu["command_menu.rs"]
    AccessContext["front_core::access_context"]
    ConditionalAvail["front_core::conditional_availability"]
    MetadataStore["front_core::metadata_store::CommandMenuItem"]
    ObjectMeta["front_core::projection::ObjectMetadata"]
    SearchQuery["front_core::query_builder::SearchQueryArgs"]
    SearchLib["front_core::search"]
    AvatarUI["front_ui::components::avatar"]
    IconColor["front_ui::icons::color::object_icon_color"]
    OverlayUI["front_ui::components::overlay_support"]
    AppState["app.rs AuthState, WorkspaceAccess, server_url"]
    RecordsLoader["records.rs load_command_menu_items"]
    CmdWireProbe["reference-command-menu-items-probe.py"]
    ShellE2E["shell-conditional-availability-e2e.mjs"]

    CommandMenu --> AccessContext
    CommandMenu --> ConditionalAvail
    CommandMenu --> MetadataStore
    CommandMenu --> ObjectMeta
    CommandMenu --> SearchQuery
    CommandMenu --> SearchLib
    CommandMenu --> AvatarUI
    CommandMenu --> IconColor
    CommandMenu --> OverlayUI
    CommandMenu --> AppState
    CommandMenu --> RecordsLoader
    CmdWireProbe -. audits .-> CommandMenu
    ShellE2E -. observes .-> CommandMenu
```

**Diagram sources**
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [command_menu.rs:475-L496](file://rust/crates/front-app/src/command_menu.rs#L475-L496)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)
- [reference-command-menu-items-probe.py:1-L32](file://rust/tools/reference-command-menu-items-probe.py#L1-L32)
- [shell-conditional-availability-e2e.mjs:1-L40](file://rust/tools/shell-conditional-availability-e2e.mjs#L1-L40)

Coupling and cohesion observations:

- High cohesion inside `CommandMenu`: routing, filtering, search, accessibility, dynamic icon generation, and rendering are tightly integrated around one overlay.
- Medium coupling to `front_core` access context, conditional expressions, metadata store, and search libraries, providing a clean API boundary for business logic.
- Low UI coupling beyond the avatar helper and overlay helpers.
- New coupling to `front_ui::icons::color::object_icon_color` introduces a direct dependency for rendering per-object icons in the filter popup.
- Potential risk: `menu_key_to_href` and `command_items` contain domain-specific mappings such as hardcoded workspace routes and built-in action keys; adding new actions should follow that same route-resolution pattern.
- The new test surfaces depend directly on the command menu wire shape and expression roots, so adding command menu items affects both the runtime overlay and the parity probes.

**Section sources**
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [command_menu.rs:201-L453](file://rust/crates/front-app/src/command_menu.rs#L201-L453)

## Performance Considerations
- Debounced search: a 300 ms timeout is used before querying. The effect guards against stale results by comparing `search_revision` and the current query value.
- Max result cap: `MAX_SEARCH_RESULTS` limits backend work and downstream DOM growth.
- Memoization: combined items, sections, filter options, and indexed items are recomputed with `Memo::new` only when their dependencies change.
- Duplicate prevention: a `HashSet` prevents duplicate metadata items.
- Asynchronous isolation: metadata loads and searches run with scoped spawning so stale effects can safely return early.
- Animation frame gating: panel entry and input focus are deferred to avoid jank on mount.
- CSS panel width is fixed at 400 px, avoiding layout recalculation caused by resizing panels.
- The input field now uses `height: auto` with zero padding rather than a large fixed pixel height, reducing the chance of unintended inherited height causing unnecessary overflow calculations.
- E2E conditional availability hooks deliberately cap captured wire calls and WebSocket frames to prevent runaway memory pressure in browser-side storage.

Optimization opportunities that do not contradict current behavior:

- Avoid rebuilding the complete evaluated context when only the query changes.
- Consider throttling metadata reloads more aggressively when both objects and command items are already fresh.
- Separate filter state from record query state if future work adds independent persistent filters.
- The popup is now a pure client-side filtered subset of Rust-computed options; further optimization could throttle client search input similarly to the record query if large catalogs cause re-render churn.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely cause | Diagnostic step |
|---|---|---|
| Opening hotkeys do nothing | Target may be an editable element, or the window listener cleanup may have removed it. | Inspect the active element and confirm `keydown` listeners via `probe-cmd.mjs`. |
| `Esc` clears query instead of closing overlay | The implementation preserves existing query content while clearing it; the overlay closes only when the input is empty. | Check whether the input still contains text after pressing Escape. |
| Record search never completes | Token missing, overlay closed, revision mismatch, network error, or no searchable objects included. | Confirm tokens, query length, `selected_filter`, and network events captured by the probe script. |
| Filter popup appears in wrong place | Positioning depends on absolute positioning relative to the header; CSS changes or portal nesting could affect it. | Compare `command-menu-filter-popup` rect and parent geometry in parity captures. |
| Filter popup does not close on outside click | A mousedown target may still be inside the popup or inside the filter button anchor. | Verify the target has no closest element for `#command-menu-filter-popup` and is not the filter button. |
| External paths injected via metadata commands are ignored | `safe_navigation_path` rejects `//`, backslashes, and control characters. | Validate the raw `payload.path`. |
| Record avatar shows a square for people | Singular name differs from expected variants. | Confirm the record reports `person`, `workspaceMember`, or `workspace_member`. |
| Hidden objects do not appear in filter | The eye toggle is off and the object’s `is_searchable` is false. | Enable the show-hidden switch and verify `object_filter_options` includes it after the active/channel constraints. |
| Selected filter is not highlighted | The option may lack `data-selected=""`; styling relies on that attribute rather than a `.selected` class. | Inspect the option button attributes and compare with `.command-menu-filter-option[data-selected]`. |
| External path resolves to `None` | Either the payload path failed sanitization, or a metadata key such as `GO_TO_DASHBOARDS` has no matching active object. | Check `safe_navigation_path` for payload paths, and inspect object metadata for the targeted singular name. |
| Filter popup row shape or object set differs from Twenty | Expected; row shape (32 px rows, 12 px radius, object icons, selection checks, auto-focused search) is matched, but the Nudge fixture metadata does not expose the full Twenty object graph and the custom switch replaces the reference popover control. | Cross-check `command-menu-reference-filter.json` against `command-menu-nudge-after-filter.json`. |
| Input box measures taller than expected | The port now uses `height: auto` and zero padding; confirm the rendered input is 16 px tall at the expected x offset. | Check the input rect in `command-menu-nudge-after.json` versus the parity summary’s noted 16 px target. |
| Drawer Search button does nothing | Unusual, because the command-menu trigger is wired through the same signal; inspect whether the event reaches the Command Menu opener before collapsing state interferes. | Check the drawer-header wiring in parity evidence and ensure the first header action still has the command-menu binding at x≈162. |
| Section heading reads “Commands” instead of appearing as expected | Review item sections: record-derived rows belong to `Results`, while other metadata commands may still carry `Commands`. | Inspect the final section array produced by `section_items` and verify record items are placed first. |
| Reference command menu items probe returns errors | The reference GraphQL schema lacks some fields requested by the probe. | Inspect `reference-command-menu-items.json`; `isSystemSideEffect` and the port-shaped pagination query are intentionally rejected. |
| Port command menu items differ from reference shape | Port uses `commandMenuItems(paging: { first: 500 }, filter: {})` returning edges; reference uses a flat `commandMenuItems` list. | Compare `port-shape` and `reference-shape` in the parity artifacts. |
| Conditional availability e2e detects few visible gated rows | Many commands require non-empty record selection context that is absent at shell-root open. | Check `gatedVisible`, `wireNodes`, `netCalls`, `selectionChecked`, and the painted menu rows in `shell-conditional-availability-summary.json`. |
| WebSocket command frames are not captured | The injected WebSocket wrapper only logs message events and trims history to 60 frames. | Inspect `wsFrames` and `wsCommandFrames` in the per-side wire output. |
| E2E finds no panel | The opener may have failed, the incorrect panel selector was passed, or the reference surface renders a different panel marker. | Verify `config.panel`, whether “Command Menu” clicked or `k` pressed, and `existing.found` in the runner. |

**Section sources**
- [command_menu.rs:201-L278](file://rust/crates/front-app/src/command_menu.rs#L201-L278)
- [command_menu.rs:530-L725](file://rust/crates/front-app/src/command_menu.rs#L530-L725)
- [command_menu.rs:725-L875](file://rust/crates/front-app/src/command_menu.rs#L725-L875)
- [command_menu.rs:1123-L1244](file://rust/crates/front-app/src/command_menu.rs#L1123-L1244)
- [reference-command-menu-items.json:1-L153](file://rust/parity/ui/reference-command-menu-items.json#L1-L153)
- [port-command-menu-items.json:221-L460](file://rust/parity/ui/port-command-menu-items.json#L221-L460)
- [shell-conditional-availability-summary.json:1-L55](file://rust/parity/ui/shell-conditional-availability-summary.json#L1-L55)
- [UI_PARITY.md:1763-L1779](file://rust/UI_PARITY.md#L1763-L1779)
- [UI_PARITY.md:1999-L2001](file://rust/UI_PARITY.md#L1999-L2001)

## Conclusion
The Command Menu implementation aligns closely with the 2.61.0 reference behavior: it derives context from the route, filters items through inclusion rules and JSON expressions, sorts results into stable sections, performs debounced record searches over searchable objects, renders record avatars with correct circle/square rules, enforces safe navigation paths, and supports cross-platform hotkey modifiers. Its four captured parity states provide concrete evidence for the default, filtered, typed-query, and results layouts.

The most significant UI update is the restructured object filter popup and corresponding input styling. The search input now measures 13 px font size at 16 px height with no leading icon, matching the Twenty reference parity artifact, while the filter dropdown renders a structured dialog-like tree with an object header, a client-side search-input row, separators, grouped options, dynamic colored icons, selection state driven by `data-selected`, an all-objects row, and a show-hidden eye switch. These changes are reflected directly in the port parity artifact `command-menu-nudge-after.json`.

Measured parity confirms that the patched port now reproduces the reference panel width, section headings, row pitch, record-avatar shapes, searchable-object query parameters, and the filter popup’s 32 px rows with 12 px rounded rows, object icons, selection checks, and auto-focused search input. The section heading now begins with “Results,” replacing the previous “Commands” label observed in earlier ports. Remaining deviation belongs to the open-item ledger: missing motion and mobile layout fixes, the absent reference expand button, a manual switch replacement for the reference popover, command/menu routing differences for task and note records, and fixture/metadata differences between Twenty and the Nudge parity seed.

Command payloads are similarly anchored to workspace metadata where appropriate. `GO_TO_DASHBOARDS` now resolves through the active `dashboard` object by calling `object_route`, producing `/objects/dashboards` when a matching object exists, with test coverage confirming `None` when no dashboard object is present. Other object indexes use the same resolution strategy, while workflows, runs, settings, and AI chat continue to resolve to hard-coded server-managed routes. There is no static `/dashboards` fallback in this implementation.

The drawer-header integration that accompanies this group is narrowly about extending the sibling action cluster. The existing Search button remains at the first action position (verified at x=162 in drawer geometry and command-menu parity evidence) and continues to open the Command Menu through the same header action wiring. The new second action controls sidebar collapse/expand rather than invoking the command menu, leaving the command-menu entry point and trigger unchanged.

The broader command-menu test surface is no longer limited to DOM-based UI parity. `reference-command-menu-items-probe.py` audits the port and reference backend contracts, identifying that the port returns 113 metadata items with 106 gated on conditional availability while the reference rejects the probe’s field set because `isSystemSideEffect` is absent. `shell-conditional-availability-e2e.mjs` then observes real fetch, XMLHttpRequest, and WebSocket traffic when opening the shell root, captures selection state, and records a summary showing 0 gated wire nodes for the reference capture versus 113 wire nodes and 106 gated items for the port, with only 11 gated items visible as menu rows—mostly settings-related entries—with the port’s rich expression roots reflecting the empty evaluation context supplied at shell-root open.

Primary maintenance surface remains the command-item pipeline: routing resolution, section assignment, evaluation context construction, keyboard handling, the searchable-object inclusion list, the object-filter popup template, section-heading labeling, the updated input/style rules in `command-menu.css`, and the parity probes covering backend wire shape and runtime conditional availability.