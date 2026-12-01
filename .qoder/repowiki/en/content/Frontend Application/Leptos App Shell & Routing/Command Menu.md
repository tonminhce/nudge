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
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Conclusion](#conclusion)

## Introduction
This document describes the Command Menu implementation that was ported to match the upstream 2.61.0 reference layout. The feature is a globally reachable search-and-navigation overlay for commands, record creation, object navigation, and searchable records. It integrates with workspace metadata, contextual availability expressions, avatar rendering, safe routing, and four captured parity states: default, filtered, typed query, and results.

A major change from earlier versions is the object filter popup used when opening a command menu. Instead of a simple class-driven selection row, it now mirrors the reference popup structure: an “Object” header, a client-side search-input row, a separator, grouped selectable options under `role="group"`, dynamic object icons generated through `front_ui::icons::color::object_icon_color`, selected state driven by `data-selected` rather than a `.selected` CSS class, an all-objects option using cube/circle icon semantics, and a “Show hidden objects” pill switch controlled by `aria-checked`.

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
    ReferenceCapture["command-menu-reference.json"]
    AfterCapture["command-menu-nudge-after.json"]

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
```

**Diagram sources**
- [layout.rs:278-L284](file://rust/crates/front-app/src/layout.rs#L278-L284)
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)
- [command-menu.css:1-L25](file://rust/crates/front-app/assets/command-menu.css#L1-L25)
- [index.html:50-L104](file://rust/crates/front-app/index.html#L50-L104)
- [capture-command-menu.mjs:1-L23](file://rust/tools/capture-command-menu.mjs#L1-L23)
- [probe-cmd.mjs:1-L20](file://rust/tools/probe-cmd.mjs#L1-L20)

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
- Mapped legacy actions such as `GO_TO_PEOPLE`, `GO_TO_OPPORTUNITIES`, workflow/dashboard/settings/chat routes.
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
```

**Diagram sources**
- [command_menu.rs:1-L60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)
- [command_menu.rs:475-L496](file://rust/crates/front-app/src/command_menu.rs#L475-L496)
- [records.rs:248-L261](file://rust/crates/front-app/src/records.rs#L248-L261)

Coupling and cohesion observations:

- High cohesion inside `CommandMenu`: routing, filtering, search, accessibility, dynamic icon generation, and rendering are tightly integrated around one overlay.
- Medium coupling to `front_core` access context, conditional expressions, metadata store, and search libraries, providing a clean API boundary for business logic.
- Low UI coupling beyond the avatar helper and overlay helpers.
- New coupling to `front_ui::icons::color::object_icon_color` introduces a direct dependency for rendering per-object icons in the filter popup.
- Potential risk: `menu_key_to_href` and `command_items` contain domain-specific mappings such as hardcoded workspace routes and built-in action keys; adding new actions should follow that same route-resolution pattern.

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
| Filter popup row shape or object set differs from Twenty | Expected; row shape (32 px rows, 12 px radius, object icons, selection checks, auto-focused search) is matched, but the Nudge fixture metadata does not expose the full Twenty object graph and the custom switch replaces the reference popover control. | Cross-check `command-menu-reference-filter.json` against `command-menu-nudge-after-filter.json`. |
| Input box measures taller than expected | The port now uses `height: auto` and zero padding; confirm the rendered input is 16 px tall at the expected x offset. | Check the input rect in `command-menu-nudge-after.json` versus the parity summary’s noted 16 px target. |
| Drawer Search button does nothing | Unusual, because the command-menu trigger is wired through the same signal; inspect whether the event reaches the Command Menu opener before collapsing state interferes. | Check the drawer-header wiring in parity evidence and ensure the first header action still has the command-menu binding at x≈162. |
| Section heading reads “Commands” instead of appearing as expected | Review item sections: record-derived rows belong to `Results`, while other metadata commands may still carry `Commands`. | Inspect the final section array produced by `section_items` and verify record items are placed first. |

**Section sources**
- [command_menu.rs:201-L278](file://rust/crates/front-app/src/command_menu.rs#L201-L278)
- [command_menu.rs:530-L725](file://rust/crates/front-app/src/command_menu.rs#L530-L725)
- [command_menu.rs:725-L875](file://rust/crates/front-app/src/command_menu.rs#L725-L875)
- [command_menu.rs:1123-L1244](file://rust/crates/front-app/src/command_menu.rs#L1123-L1244)
- [UI_PARITY.md:1763-L1779](file://rust/UI_PARITY.md#L1763-L1779)
- [UI_PARITY.md:1999-L2001](file://rust/UI_PARITY.md#L1999-L2001)

## Conclusion
The Command Menu implementation aligns closely with the 2.61.0 reference behavior: it derives context from the route, filters items through inclusion rules and JSON expressions, sorts results into stable sections, performs debounced record searches over searchable objects, renders record avatars with correct circle/square rules, enforces safe navigation paths, and supports cross-platform hotkey modifiers. Its four captured parity states provide concrete evidence for the default, filtered, typed-query, and results layouts.

The most significant update is the restructured object filter popup and corresponding input styling. The search input now measures 13 px font size at 16 px height with no leading icon, matching the Twenty reference parity artifact, while the filter dropdown renders a structured dialog-like tree with an object header, a client-side search-input row, separators, grouped options, dynamic colored icons, selection state driven by `data-selected`, an all-objects row, and a show-hidden eye switch. These changes are reflected directly in the port parity artifact `command-menu-nudge-after.json`.

Measured parity confirms that the patched port now reproduces the reference panel width, section headings, row pitch, record-avatar shapes, searchable-object query parameters, and the filter popup’s 32 px rows with 12 px rounded rows, object icons, selection checks, and auto-focused search input. The section heading now begins with “Results,” replacing the previous “Commands” label observed in earlier ports. Remaining divergence belongs to the open-item ledger: missing motion and mobile layout fixes, the absent reference expand button, a manual switch replacement for the reference popover, command/menu routing differences for task and note records, and fixture/metadata differences between Twenty and the Nudge parity seed.

The drawer-header integration that accompanies this group is narrowly about extending the sibling action cluster. The existing Search button remains at the first action position (verified at x=162 in drawer geometry and command-menu parity evidence) and continues to open the Command Menu through the same header action wiring. The new second action controls sidebar collapse/expand rather than invoking the command menu, leaving the command-menu entry point and trigger unchanged.

Primary maintenance surface remains the command-item pipeline: routing resolution, section assignment, evaluation context construction, keyboard handling, the searchable-object inclusion list, the object-filter popup template, section-heading labeling, and the updated input/style rules in `command-menu.css`.