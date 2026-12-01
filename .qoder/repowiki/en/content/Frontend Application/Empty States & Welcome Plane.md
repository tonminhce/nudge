# Empty States & Welcome Plane

<cite>
**Referenced Files in This Document**   
- [empty-states.css](file://rust/crates/front-app/assets/empty-states.css)
- [icon-states.css](file://rust/crates/front-app/assets/icon-states.css)
- [style.css](file://rust/crates/front-app/assets/style.css)
- [record_empty_state.rs](file://rust/crates/front-app/src/record_empty_state.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [avatar.rs](file://rust/crates/front-ui/src/components/avatar.rs)
- [color.rs](file://rust/crates/front-ui/src/icons/color.rs)
- [capture-icon-colors.mjs](file://rust/tools/capture-icon-colors.mjs)
- [capture-nudge-empty-states.mjs](file://rust/tools/capture-nudge-empty-states.mjs)
- [capture-nudge-permission-denied.mjs](file://rust/tools/capture-nudge-permission-denied.mjs)
- [capture-nudge-welcome.mjs](file://rust/tools/capture-nudge-welcome.mjs)
- [measure-reference-welcome.mjs](file://rust/tools/measure-reference-welcome.mjs)
- [welcome-plane-alignment-2026-12-01.md](file://rust/parity/ui/welcome-plane-alignment-2026-12-01.md)
</cite>

## Table of Contents
1. Introduction
2. Scope and Architecture
3. Record Grid Empty States
4. Welcome Plane Alignment
5. Icon Color Correction and Object Hue Map
6. Parity Tooling and Evidence
7. Testing Strategy
8. Troubleshooting Guide
9. Conclusion

## Introduction

This page documents the empty-state system added to the Nudge frontend, together with its supporting welcome plane port, avatar/icon coloring corrections, and parity evidence. The changes span four layers:

| Layer | Responsibility | Relevant files |
|---|---|---|
| Decision logic | Determines which empty state message and action to show for a record grid | [record_empty_state.rs](file://rust/crates/front-app/src/record_empty_state.rs) |
| Visual presentation | Styles empty-state illustrations, moving-image parallax, light/dark assets, settings placeholders | [empty-states.css](file://rust/crates/front-app/assets/empty-states.css) |
| Branding and authentication layout | Aligns the upstream welcome markup structure, workspace badge seed, focus handling, and related styles | [auth.rs](file://rust/crates/front-app/src/auth.rs), [style.css](file://rust/crates/front-app/assets/style.css) |
| Color tokens | Computes stable hues from names or object metadata, including custom-object hash fallback | [avatar.rs](file://rust/crates/front-ui/src/components/avatar.rs), [color.rs](file://rust/crates/front-ui/src/icons/color.rs) |

The goal is not to copy Twenty into the repository verbatim; it is to implement the equivalent rendering, accessibility, alignment, and visual behavior using Nudge's Leptos components, design tokens, and Twenty 2.61.0 references.

## Scope and Architecture

The implementation has two distinct subsystems.

### Record-grid empty states

```mermaid
flowchart TD
    Input["GridEmptyStateInput"] --> CheckLoadFailed{"Load failed?"}
    CheckLoadFailed -->|Yes| ErrorState["Error index<br/>No action"]
    CheckLoadFailed -->|No| CheckCreateAllowed{"Can create?"}
    CheckCreateAllowed -->|No| NoCreateState["No records found<br/>Create denied<br/>No action"]
    CheckCreateAllowed -->|Yes| CheckRemote{"Remote table?"}
    CheckRemote -->|Yes| RemoteState["No data available<br/>Go to Settings"]
    CheckRemote -->|No| CheckSoftDelete{"Deleted filter active?"}
    CheckSoftDelete -->|Yes| DeletedState["No deleted records<br/>Remove deleted filter"]
    CheckSoftDelete -->|No| CheckFilters{"Has applied filters?"}
    CheckFilters -->|No| CreateState["Add first record<br/>Add a record"]
    CheckFilters -->|Yes| SearchState["No matches found<br/>Add a record"]
```

**Diagram sources**
- [record_empty_state.rs:19-71](file://rust/crates/front-app/src/record_empty_state.rs#L19-L71)
- [record_empty_state.rs:76-121](file://rust/crates/front-app/src/record_empty_state.rs#L76-L121)

A `GridEmptyStateInput` carries loading state, permission information, remote-table status, soft-delete filter activation, applied filters, and object labels. The resolver returns one of four placeholder slugs:

| Placeholder slug | When it applies | Action |
|---|---|---|
| `error_index` | A load failure occurs | None |
| `no_record` | Can create; no filters; normal initial state | Add a record |
| `no_deleted_record` | Soft delete field exists and matches the view filters | Remove deleted filter |
| `no_match_record` | Has applied filters but nothing matched | Add a record |

There are two additional rendered cases derived from this decision tree:

| User-visible scenario | State | Notes |
|---|---|---|
| Plain empty record grid | Placeholder + optional add-record button | Workflow runs use a workflow-specific title instead of the default label |
| Remote table without local records | Placeholder + Go to Settings | Requires the user to adjust their remote source configuration |
| Permission denied when creating | Title reads “No records found” with an explicit create-denied subtitle | Visually identical to the plain-empty placeholder slug |
| Load failure | Error index placeholder | No action is offered because the issue is external to user input |

### Welcome plane

The welcome page is a pre-authentication surface. Its layout was aligned to the Twenty 2.61.0 reference by changing brand markup, heading wrap structure, form wrapper hierarchy, focus handling, badge sizing, and related CSS rules. It persists the session token and workspace identifier through `write_storage`, updates the runtime `AuthState`, then navigates to `/objects/people`.

```mermaid
graph TB
    Browser["Browser"] --> AuthPage["AuthPage"]
    AuthPage --> TokenStorage["Persist nudge.token and nudge.workspaceId"]
    AuthPage --> Redirect["Navigate to /objects/people"]
    Layout["WorkspaceLayout"] --> Unauthenticated["Redirect to /welcome"]
    Layout --> AppShell["Authenticated workspace shell"]
    EmptyState["RecordEmptyState resolver"] --> Grid["Record grid render"]
    Grid --> EmptyStates["empty-states.css visual states"]
```

**Diagram sources**
- [auth.rs:1-L200](file://rust/crates/front-app/src/auth.rs#L1-L200)
- [auth.rs:311-L400](file://rust/crates/front-app/src/auth.rs#L311-L400)
- [layout.rs:97-L135](file://rust/crates/front-app/src/layout.rs#L97-L135)
- [layout.rs:157-L235](file://rust/crates/front-app/src/layout.rs#L157-L235)
- [record_empty_state.rs:76-L121](file://rust/crates/front-app/src/record_empty_state.rs#L76-L121)
- [empty-states.css:1-L20](file://rust/crates/front-app/assets/empty-states.css#L1-L20)

**Section sources**
- [record_empty_state.rs:1-L121](file://rust/crates/front-app/src/record_empty_state.rs#L1-L121)
- [auth.rs:1-L200](file://rust/crates/front-app/src/auth.rs#L1-L200)
- [auth.rs:311-L400](file://rust/crates/front-app/src/auth.rs#L311-L400)
- [layout.rs:1-L235](file://rust/crates/front-app/src/layout.rs#L1-L235)

## Record Grid Empty States

### Decision matrix

The resolver applies conditions in this order:

1. Load failure → error index state
2. Cannot create → “No records found” with create-denied subtitle
3. Remote table → “No Data Available for Remote Table”
4. Soft-delete filter active → “No Deleted `<singular>` found”
5. No filters and allow creation → “Add your first `<singular>`” or workflow-run specific copy
6. Filters applied → “No `<plural>` found”

```mermaid
flowchart TD
    Start(["resolve_grid_empty_state"]) --> LoadFailed{"load_failed"}
    LoadFailed -->|true| ReturnError["ErrorIndex"]
    LoadFailed -->|false| CanCreate{"can_create"}
    CanCreate -->|false| ReturnDenied["NoRecord<br/>create denied"]
    CanCreate -->|true| IsRemote{"is_remote"}
    IsRemote -->|true| Remote["NoRecord<br/>Go to Settings"]
    IsRemote -->|false| HasFilter{"soft-delete filter"}
    HasFilter -->|true| Deleted["NoDeletedRecord<br/>Remove deleted filter"]
    HasFilter -->|false| HasApplied{"has_applied_filters"}
    HasApplied -->|false| First["NoRecord<br/>Add a record (or Go to Settings if allowed)"]
    HasApplied -->|true| Match["NoMatchRecord<br/>Add a record"]
```

**Diagram sources**
- [record_empty_state.rs:76-L121](file://rust/crates/front-app/src/record_empty_state.rs#L76-L121)
- [record_empty_state.rs:123-L133](file://rust/crates/front-app/src/record_empty_state.rs#L123-L133)

### Plain empty, search empty, no match, and remote table

These scenarios share most of the visual structure and differ primarily through title, subtitle, placeholder slug, and whether an actionable button is rendered.

| Scenario | Condition | Button |
|---|---|---|
| Plain empty | Not remote, can create, no filters | Optional “Add a \<singular\>” |
| Workflow empty | Same as plain, but object name is `workflow` | Same conditional button |
| Search empty | Applied filters exist with no results | Optional “Add a \<singular\>” |
| Remote table | Object is marked remote | “Go to Settings” |
| Permission denied | Creation is disabled | None |

### Deleted-view and permission-denied semantics

A “deleted view” in the empty-state model means the current query is actively filtering on the soft-delete field. Detection is based on:

- The object defining a `deletedAt` field
- View-level or rule-level filters referencing that field
- Operand/value combinations that represent an active deletion filter

```mermaid
flowchart TD
    FieldCheck["Does the object define deletedAt?"] -->|No| NotDeleted["No soft-delete state"]
    FieldCheck -->|Yes| FieldId["Resolve deletedAt field ID"]
    FieldId --> ScanRules{"Scan filters/rules"}
    ScanRules --> MatchesFilter{"Matches deletedAt filter?"}
    MatchesFilter -->|No| NotDeleted
    MatchesFilter -->|Yes| ActiveDeleted["Soft-delete filter active"]
```

**Diagram sources**
- [record_empty_state.rs:135-L167](file://rust/crates/front-app/src/record_empty_state.rs#L135-L167)
- [record_empty_state.rs:169-L200](file://rust/crates/front-app/src/record_empty_state.rs#L169-L200)

Permission denial is deliberately treated as a subtype of plain-empty visual behavior rather than a separate empty-state family. It uses the same placeholder slug and illustration while presenting an explanatory subtitle telling the user they cannot create records for the object. The capture tool validates this by patching metadata so `canCreateAllRecords` becomes false, then waits for text containing “not allowed”.

### Presentation rules

The empty-state presentation layer owns these responsibilities:

- Centered vertical layout inside the grid container
- Fixed-size illustration frame using design tokens
- Light-themed background illustration versus dark-themed replacement
- Moving-parallax foreground illustration controlled by CSS variables
- Title, description, and action styling consistent with Twenty tokens
- Respectful treatment of `prefers-reduced-motion`
- Dedicated `.settings-empty-placeholder` rules used where applicable

| Class | Role |
|---|---|
| `.record-grid-empty` | Main centered flex column |
| `.record-grid-empty-visual` | Frame bounding the illustration |
| `.record-grid-empty-placeholder` | Wrapper positioning static and moving image layers |
| `.record-grid-empty-placeholder-bg` | Static background illustration |
| `.record-grid-empty-placeholder-moving` | Parallax foreground illustration |
| `.record-grid-empty-placeholder-dark` | Dark-theme asset visibility gate |
| `.record-grid-empty-content` | Text and action container |
| `.record-grid-empty-title` | Primary title typography |
| `.record-grid-empty-description` | Secondary explanatory copy |
| `.record-grid-empty-action` | Inline action layout |

**Section sources**
- [record_empty_state.rs:19-L133](file://rust/crates/front-app/src/record_empty_state.rs#L19-L133)
- [record_empty_state.rs:135-L200](file://rust/crates/front-app/src/record_empty_state.rs#L135-L200)
- [empty-states.css:1-L102](file://rust/crates/front-app/assets/empty-states.css#L1-L102)

## Welcome Plane Alignment

### Structural changes

The upstream Twenty welcome plane was used as the structural target for parity rather than its exact markup class names. Key changes include:

- The Avatar root renders a `<span>` to match Base UI instead of `<div>`.
- Brand markup contains an inner container under `.auth-brand`; `.auth-brand` is explicitly `position: static` and width/height-constrained.
- `.auth-brand-inner` positions the logo and workspace badge relative to it.
- Badge wrap restores an explicit absolute positioning anchor (`right: -12px; bottom: -12px`) and inherits `text-align: start` from the brand wrapper.
- Heading spacing moved to dedicated wrappers — `.auth-heading-inner` holds margin — rather than being distributed across loose element selectors.
- Form spacing moved to `.auth-form-wrap` (outer) and `.auth-form-inner` (inner).
- Submit row received `position: relative` and footer top margin was removed to align computed rectangles.
- Email input is wrapped in `.auth-input-wrap` and exposed as a flex item.
- Card container geometry and centering were adjusted to match the reference layout.
- Focus is applied through a `NodeRef` effect instead of an `autofocus` attribute.
- `aria-label` was removed from the card to match upstream markup behavior.
- Logo link color uses the theme’s UA link color rather than a hardcoded blue RGB value.
- The workspace badge composes both a display-name prop and a separate colour-seed prop mirroring `getWorkspaceAvatarColorSeed = getAvatarInitial`.

```mermaid
flowchart TD
    Root[".auth-layout"] --> Card[".auth-card"]
    Card --> Brand[".auth-brand"]
    Brand --> BrandInner[".auth-brand-inner"]
    BrandInner --> LogoLink[".auth-logo"]
    BrandInner --> BadgeWrap[".auth-workspace-badge-wrap"]
    BadgeWrap --> BadgeSpan["Avatar <span>.t-avatar-root"]
    Card --> Heading[".auth-heading > .auth-heading-inner"]
    Heading --> HeadingText[".auth-heading-text"]
    Card --> FormWrap[".auth-form-wrap > .auth-form-inner"]
    FormWrap --> Form[".auth-form"]
```

**Diagram sources**
- [auth.rs:1-L200](file://rust/crates/front-app/src/auth.rs#L1-L200)
- [auth.rs:311-L400](file://rust/crates/front-app/src/auth.rs#L311-L400)
- [avatar.rs:1-L120](file://rust/crates/front-ui/src/components/avatar.rs#L1-L120)
- [avatar.rs:200-L237](file://rust/crates/front-ui/src/components/avatar.rs#L200-L237)
- [welcome-plane-alignment-2026-12-01.md:12-L46](file://rust/parity/ui/welcome-plane-alignment-2026-12-01.md#L12-L46)

### Measured alignment

The alignment audit reports that measured differences fell from 136 to 57 after the `feature/welcome-plane-2` lane adjustments. Every rectangle lines up within approximately 0.0156 pixels, including brand at `y=268.484375`, heading at `y=388.484375`, form at `y=484.5`, and footer at `y=616.5`.

The remaining 57 items group into four categories:

| Group | Remaining items | Reason |
|---|---:|---|
| Badge glyph and hue | 23 | Reference shows `M` from `My Workspace`; port uses `N` from the hard-coded demo workspace name. The initial character also drives the avatar hue via `stringToThemeColor`, producing crimson vs tomato. |
| Heading text width | 12 | “Welcome, My Workspace.” vs “Welcome, Nudge.” produces different x/wrap widths. |
| Container mapping | 14 | Harness maps the upstream `.swdi819` page container against the port’s `.auth-card`/`.auth-layout`; the port keeps an extra card level carrying the reference container’s geometry. |
| Footer legal targets | 2 | Frontend routes point at `/privacy-policy` and `/terms`, which hit the wildcard route and render `NotFoundPage`. |

The `welcome-shell-probe` container chain confirms that the final `position`/`min-height` delta sits on the page container rather than the brand, and footer margins are now `0` on both sides.

### Validation tooling

Two tools participate in welcome-plane parity:

- `measure-reference-welcome.mjs` measures the upstream Twenty reference DOM and computed styles and writes them to `reference-welcome-dom-2026-12-01.json`.
- `capture-nudge-welcome.mjs` captures the Nudge welcome page against selectors such as `.auth-card`, `.auth-brand`, `.auth-heading-text`, `.auth-submit-row`, and footer links, then diffs the result against `welcome-reference.json`.

The baseline/final comparison files `welcome-baseline-*` and `welcome-after-2026-12-01-*` verify that re-captures remain stable around the documented 57-item breakdown.

**Section sources**
- [auth.rs:1-L200](file://rust/crates/front-app/src/auth.rs#L1-L200)
- [auth.rs:311-L400](file://rust/crates/front-app/src/auth.rs#L311-L400)
- [style.css:1-L628](file://rust/crates/front-app/assets/style.css#L1-L628)
- [main.rs:193-L206](file://rust/crates/front-app/src/main.rs#L193-L206)
- [avatar.rs:200-L237](file://rust/crates/front-ui/src/components/avatar.rs#L200-L237)
- [welcome-plane-alignment-2026-12-01.md:1-L100](file://rust/parity/ui/welcome-plane-alignment-2026-12-01.md#L1-L100)
- [capture-nudge-welcome.mjs:1-L70](file://rust/tools/capture-nudge-welcome.mjs#L1-L70)
- [measure-reference-welcome.mjs:1-L73](file://rust/tools/measure-reference-welcome.mjs#L1-L73)

## Icon Color Correction and Object Hue Map

### Problem space

Icons appear in multiple locations across the frontend: avatars, navigation drawer items, header controls, toolbar buttons, and icon-button variants. Their colors must resolve consistently in both light and dark themes and should not depend on incidental DOM inheritance.

The correction covers three areas:

1. **Avatar hue computation** — a stable, deterministic hue based on a string seed.
2. **Object metadata hue resolution** — explicit object color, standard-object fallback, then custom-object hash.
3. **Icon-button and toolbar styling** — variant-aware background and semantic accent color rules in the application stylesheet.

### Avatar color derivation

The Avatar component computes:

- An initial from the display name.
- A color seed preferring an explicit `color_seed` over the name.
- A hue via a deterministic JavaScript hash mapped into the theme's `HUES` array.
- CSS custom properties for text color, background, and border according to avatar size, shape, and variant.
- A neutral fallback when the initial is empty.

```mermaid
flowchart TD
    Name["Name or color seed"] --> Hash["Hash into HUES index"]
    Hash --> Hue["Resolved theme hue"]
    Name --> Initial["Derived initial"]
    Initial -->|Empty| Neutral["Neutral color and transparent background"]
    Initial -->|Present| Styled["Colored avatar style"]
```

**Diagram sources**
- [avatar.rs:1-L120](file://rust/crates/front-ui/src/components/avatar.rs#L1-L120)
- [avatar.rs:120-L237](file://rust/crates/front-ui/src/components/avatar.rs#L120-L237)

### Object hue map

The object hue map resolves icon color for navigation and object representations as follows:

```mermaid
flowchart TD
    Metadata["name_singular, explicit color, is_system"] --> System{"is_system?"}
    System -->|Yes| Gray["gray"]
    System -->|No| Explicit{"Explicit color present and known?"}
    Explicit -->|Yes| Named["Use named hue"]
    Explicit -->|No| Blank{"Empty singular name?"}
    Blank -->|Yes| Gray
    Blank -->|No| Standard{"Known standard object?"}
    Standard -->|Yes| Fallback["Standard fallback hue"]
    Standard -->|No| Custom["Hashed custom-object hue"]
```

**Diagram sources**
- [color.rs:32-L68](file://rust/crates/front-ui/src/icons/color.rs#L32-L68)
- [color.rs:70-L114](file://rust/crates/front-ui/src/icons/color.rs#L70-L114)

The map distinguishes five phases:

| Phase | Logic | Result |
|---|---|---|
| System object | `is_system` is true | `gray` |
| Explicit valid hue | Provided color trims to a known hue name | That hue |
| Blank name | Empty `name_singular` | `gray` |
| Standard object | Matches predefined standard objects | Predefined fallback |
| Custom object | Hashes name across non-gray hues | Deterministic custom hue |

Standard-object mappings are preserved upstream: company/person map to blue, task/taskTarget/note/noteTarget map to turquoise, and opportunity maps to red. Custom objects like invoice, ticket, lead, employee, product, and project have test-backed deterministic hues.

### Where icon colors apply

| Area | Implementation | Correction |
|---|---|---|
| Navigation drawer icons | `navigation_icon` derives color through `object_icon_color` | Consistent per-object hue |
| Header controls | Icon colors use token constants like `FONT_SECONDARY` | Semantic token consistency |
| Icon buttons | `icon-states.css` defines variant-aware hover, active, disabled, and semantic accent colors | Hover/active backgrounds do not override intentional semantic colors unnecessarily |
| View picker count | Toolbar text uses `COLOR_GRAY8` | Subdued indicator text |
| Avatars | `string_to_theme_color` uses `HUES` directly | Stable themed colors independent of arbitrary DOM chain |

```mermaid
classDiagram
    class ObjectMetadata {
        +string name_singular
        +string icon
        +boolean is_system
    }

    class Avatar {
        +string name
        +string color_seed
        +AvatarSize size
        +AvatarShape shape
        +AvatarVariant variant
        +get_avatar_initial(name) string
        +string_to_theme_color(seed) string
    }

    class ColorResolver {
        +object_hue(name, color, is_system) string
        +object_icon_color(name, color, is_system) string
        +custom_object_hue(seed) string
    }

    class WorkspaceLayout {
        +navigation_icon(object) string
    }

    WorkspaceLayout --> ObjectMetadata : "reads"
    WorkspaceLayout --> ColorResolver : "uses object_icon_color"
    Avatar --> ColorResolver : "uses HUES"
```

**Diagram sources**
- [layout.rs:1-L96](file://rust/crates/front-app/src/layout.rs#L1-L96)
- [avatar.rs:1-L120](file://rust/crates/front-ui/src/components/avatar.rs#L1-L120)
- [color.rs:1-L114](file://rust/crates/front-ui/src/icons/color.rs#L1-L114)

### Corrected styles in icon-states.css

| Selector | Behavior |
|---|---|
| `.t-iconButton-button` | Default secondary icon color |
| Hovered/focused/active variants | Background varies by variant, preserving text icon intent |
| Ghost icon buttons | Transparent-ish backgrounds |
| Accent and danger variants | Semantic color selection for non-solid variants |
| Solid variant | Inverted foreground color appropriate for filled buttons |
| Disabled state | Reduced opacity plus a not-allowed cursor |
| `.view-picker-count` | Describes the inactive picker count using gray rather than primary font color |

**Section sources**
- [avatar.rs:1-L237](file://rust/crates/front-ui/src/components/avatar.rs#L1-L237)
- [color.rs:1-L196](file://rust/crates/front-ui/src/icons/color.rs#L1-L196)
- [icon-states.css:1-L26](file://rust/crates/front-app/assets/icon-states.css#L1-L26)
- [layout.rs:1-L96](file://rust/crates/front-app/src/layout.rs#L1-L96)

## Parity Tooling and Evidence

### Capture tools

| Tool | Purpose | Important inputs or outputs |
|---|---|---|
| `capture-icon-colors.mjs` | Captures icon colors, sweep classes, grid headers/rows, and computed token values during authentication and navigation | Environment vars include `CAPTURE_ORIGIN`, `CAPTURE_CREDS`, `CAPTURE_ROUTE`, `CAPTURE_THEME`, `CAPTURE_SWEEP_CLASSES`, `CAPTURE_OPEN_VIEW_PICKER`, `CAPTURE_OPEN_COMMAND_MENU`; outputs captured JSON and screenshots to the configured directory |
| `capture-nudge-empty-states.mjs` | Iterates configured states, opens filters, submits search/filter rules, waits for `.record-index`, and captures screenshots plus body text | Credentials and state paths come from `NUDGE_ES_CREDS` and `NUDGE_ES_STATES`; output goes to `NUDGE_ES_OUT` |
| `capture-nudge-permission-denied.mjs` | Launches Chrome for Testing, intercepts metadata responses, forces `canCreateAllRecords` false, and verifies the permission-denied empty state is reachable | Requires `CHROME_BIN`; outputs permission-denied screenshot and JSON |
| `capture-nudge-welcome.mjs` | Captures Nudge welcome markup and styles using curated selectors and diffs against a reference file | Uses `ui-parity-harness.mjs`, theme storage, and tolerance-zero diff grouping |
| `measure-reference-welcome.mjs` | Measures Twenty reference welcome selectors and saves DOM/computed-style snapshots | Writes `reference-welcome-dom-2026-12-01.json` |

### Empty-state capture flow

```mermaid
sequenceDiagram
    participant Harness as "capture-nudge-empty-states.mjs"
    participant Browser as "CDP Session"
    participant App as "Nudge Frontend"
    participant Store as "LocalStorage"

    Harness->>Browser: Open session
    Browser->>Store: Persist token/workspaceId
    Harness->>App: Navigate to state.path
    App->>Browser: Render grid or loader
    Note over App,Browser: Wait for .record-index and absence of Loading records...
    Harness->>App: Open filter bar and fill fields
    App->>Browser: Submit filter form
    Browser->>Harness: Wait for settled state
    Harness->>Browser: Screenshot + query .record-grid-empty
    Browser-->>Harness: PNG + JSON snapshot
```

**Diagram sources**
- [capture-nudge-empty-states.mjs:1-L124](file://rust/tools/capture-nudge-empty-states.mjs#L1-L124)

### Permission-denied capture flow

```mermaid
sequenceDiagram
    participant Tool as "capture-nudge-permission-denied.mjs"
    participant Chrome as "Chrome for Testing"
    participant Server as "Nudge Backend"
    participant Page as "Page DOM"

    Tool->>Chrome: Spawn headless browser
    Chrome->>Server: Navigate to base URL
    Tool->>Chrome: Enable Fetch interception for metadata
    Chrome->>Server: Request currentUser permissions
    Server-->>Chrome: Metadata response
    Chrome->>Tool: RequestPaused event
    Tool->>Chrome: Patch canCreateAllRecords = false
    Chrome->>Server: Fulfill patched response
    Tool->>Page: Navigate to object path
    Page->>Tool: Emit .record-grid-empty with “not allowed” text
    Tool->>Tool: Screenshot and write evidence
```

**Diagram sources**
- [capture-nudge-permission-denied.mjs:1-L196](file://rust/tools/capture-nudge-permission-denied.mjs#L1-L196)

**Section sources**
- [capture-icon-colors.mjs:1-L216](file://rust/tools/capture-icon-colors.mjs#L1-L216)
- [capture-nudge-empty-states.mjs:1-L124](file://rust/tools/capture-nudge-empty-states.mjs#L1-L124)
- [capture-nudge-permission-denied.mjs:1-L196](file://rust/tools/capture-nudge-permission-denied.mjs#L1-L196)
- [capture-nudge-welcome.mjs:1-L70](file://rust/tools/capture-nudge-welcome.mjs#L1-L70)
- [measure-reference-welcome.mjs:1-L73](file://rust/tools/measure-reference-welcome.mjs#L1-L73)

## Testing Strategy

The front-end testing strategy combines Rust-side static checks with CDP-driven parity captures.

### Rust checks

The app entry point asserts that:

- Upstream motion layer keyframes are bundled.
- Animation rules use Twenty duration tokens.
- Specific animation-related CSS strings exist in the bundled shared stylesheet and primitives stylesheet.
- Welcome-plane CSS structure includes expected rules such as `.auth-brand`, `.auth-brand-inner`, `.auth-heading-inner`, `.auth-form-wrap`, `.auth-form-inner`.
- The badge props pass both a display name and a computed color seed mirroring the upstream workspace-initial rule.

The icon color module also asserts:

- Every icon color resolves to a defined CSS variable.
- Unknown tokens do not resolve.
- Standard objects preserve the upstream fallback hue mapping.
- System objects and blank names remain gray.
- Explicit color overrides fallback.
- Custom-object hashes produce deterministic upstream-compatible hues.
- `object_icon_color` wraps hues in the correct step-ten token variable.
- Avatar emits a `<span>` root, no `<div>` root, seeded color precedence, size metrics, outline borders, image slot fallback, and empty-name neutral styling.

### Parity checks

Parity evidence files document expected outcomes for:

- Empty states across plain empty, no match, deleted view, remote table, permission denied, and load-failure contexts.
- Welcome-plane layout, branding, badge, form structure, focus behavior, and footer alignment.
- Object plane wire/text diffs used elsewhere in the codebase to validate broader twenty-ui alignment.

**Section sources**
- [main.rs:92-L206](file://rust/crates/front-app/src/main.rs#L92-L206)
- [avatar.rs:237-L389](file://rust/crates/front-ui/src/components/avatar.rs#L237-L389)
- [color.rs:116-L196](file://rust/crates/front-ui/src/icons/color.rs#L116-L196)

## Troubleshooting Guide

### Empty state not appearing

**Symptoms:** The grid shows a loading message indefinitely or shows no `.record-grid-empty` node.

**Checks:**

1. Ensure the backend returns valid metadata and records successfully.
2. Confirm the harness wait predicate finds `.record-index` and does not see “Loading records…” inside `document.body.innerText`.
3. Verify filter submission targets the actual selector `.record-filter-bar`.
4. Inspect the stored JSON output produced by the capture tool: it records whether the empty-state block was located.
5. For permission-denied validation, confirm the metadata patch script is running and modifying `currentUser.currentUserWorkspace.objectRecordsPermissions.canCreateAllRecords`.

### Incorrect empty-state message

**Cause:** The wrong condition wins in the resolver.

**Relevant checks:**

| Issue | Likely cause | File to inspect |
|---|---|---|
| Load failure shown as “No records found” | `load_failed` is not set | Caller supplying `GridEmptyStateInput` |
| Permission denied still offers “Add a record” | Creator-capability flags are inconsistent | Resolver and upstream metadata wiring |
| Deleted view not detected | Object lacks `deletedAt` field or operand/value pairing differs | Soft-delete detection functions |
| Remote table shows generic empty state | Remote-flag precedence should run before filter checks | Resolver order |

### Wrong icon color

**Symptoms:** Navigation drawer icons, header icons, or avatars use unexpected colors.

**Relevant checks:**

1. Verify the object metadata’s `name_singular` and `is_system` flags.
2. If an explicit object color is provided, ensure it is trimmed and listed among known hues.
3. For custom objects, remember the hue is deterministic, but it comes from a hashed custom-object map.
4. For avatar initials, verify whether the seed is the displayed name or an explicitly passed `color_seed`.
5. Confirm the theme tokens used by `object_icon_color` (`var(--t-color-\<hue\>10)`) are present in generated token files.

### Welcome plane misaligned

**Symptoms:** Reference diff still reports differences around badge, heading, form, focus, or footer.

**Relevant checks:**

1. Confirm Avatar renders `<span>` rather than `<div>` and exposes `.t-avatar-root` and `.t-avatar-fallback`.
2. Ensure brand markup has the inner `.auth-brand-inner` container and `.auth-brand` is positioned statically.
3. Confirm the badge wrap uses absolute positioning with `right: -12px; bottom: -12px` and that the `<Avatar>` receives both `name` and `color_seed`.
4. Check that heading and form margins live in `.auth-heading-inner` and `.auth-form-inner`.
5. Validate focus behavior through the `email_input_ref` NodeRef effect rather than `autofocus`.
6. Confirm the logo link no longer hardcodes a blue RGB color.
7. Re-capture with dark theme forced via `nudge.theme` and compare against `welcome-reference.json`.

**Section sources**
- [capture-nudge-empty-states.mjs:1-L124](file://rust/tools/capture-nudge-empty-states.mjs#L1-L124)
- [capture-nudge-permission-denied.mjs:71-L196](file://rust/tools/capture-nudge-permission-denied.mjs#L71-L196)
- [auth.rs:58-L70](file://rust/crates/front-app/src/auth.rs#L58-L70)
- [auth.rs:142-L190](file://rust/crates/front-app/src/auth.rs#L142-L190)
- [avatar.rs:200-L237](file://rust/crates/front-ui/src/components/avatar.rs#L200-L237)
- [welcome-plane-alignment-2026-12-01.md:1-L100](file://rust/parity/ui/welcome-plane-alignment-2026-12-01.md#L1-L100)

## Conclusion

The Nudge empty-state system separates concern cleanly:

- The resolver computes state from network, permission, remote-table, filter, and object-metadata inputs.
- The CSS presentation adapts Twenty 2.61.0 visual concepts—centered illustrations, dark/light assets, parallax movement, and accessible structure—into the existing token system.
- The welcome plane was aligned structurally and geometrically to the reference using Leptos component markup adjustments and targeted CSS rules. The latest lane verified that the remaining differences are driven by workspace-name-dependent glyph width and hue, the harness container mapping, and footer routes rather than layout drift.
- Icon color corrections unify avatar, navigation, and toolbar color decisions around a token-driven hue map, with explicit overrides, standard-object fallbacks, and deterministic custom-object hashing.

Together, these changes make empty surfaces informative rather than broken, align authentication visuals with upstream Twenty UX patterns, and remove ad hoc or inherited icon colors that could vary unpredictably across theme and context.