# Settings Pages

<cite>
**Referenced Files in This Document**
- [settings.rs](file://rust/crates/front-app/src/settings.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [capture-settings-leaf.mjs](file://rust/tools/capture-settings-leaf.mjs)
- [diff-settings-leaf.mjs](file://rust/tools/diff-settings-leaf.mjs)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [leaf-diff.md](file://rust/parity/settings/leaf/leaf-diff.md)
- [leaf-diff.json](file://rust/parity/settings/leaf/leaf-diff.json)
- [nudge-settings-experience.json](file://rust/parity/settings/leaf/nudge-settings-experience.json)
- [nudge-settings-profile.json](file://rust/parity/settings/leaf/nudge-settings-profile.json)
- [nudge-settings-community.json](file://rust/parity/settings/leaf/nudge-settings-community.json)
- [nudge-settings-developers.json](file://rust/parity/settings/leaf/nudge-settings-developers.json)
- [settings-leaf.css](file://rust/crates/front-app/assets/settings-leaf.css)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Settings Model and Grouping](#settings-model-and-grouping)
3. [Entry Point and Route Resolution](#entry-point-and-route-resolution)
4. [Navigation Groups and Sidebar](#navigation-groups-and-sidebar)
5. [Section Rendering and Content Columns](#section-rendering-and-content-columns)
6. [Profile Section](#profile-section)
7. [Community Section](#community-section)
8. [Experience Section](#experience-section)
9. [Data Model Section](#data-model-section)
10. [Developers Tabs and Placeholders](#developers-tabs-and-placeholders)
11. [Security, Sign-Out, and External Documentation](#security-sign-out-and-external-documentation)
12. [Leaf Container and Cover Image Support](#leaf-container-and-cover-image-support)
13. [Leaf Capture and Reference Rhythm](#leaf-capture-and-reference-rhythm)
14. [Adding a New Section or Category](#adding-a-new-section-or-category)
15. [Dependency and State Flow](#dependency-and-state-flow)
16. [Known Gaps and Residual Work](#known-gaps-and-residual-work)
17. [Conclusion](#conclusion)

## Introduction
The Settings pages are the Nudge frontend's entry point for workspace-level configuration and user-specific preferences. They expose 12 permission-aware routes grouped into three navigation sections: User, Workspace, and Other. The port consolidates earlier scattered routing behind a single `SettingsPage`, applies access checks before rendering, and provides real content for Profile, Experience, Data Model, Community, and a Developers placeholder.

At present:

- The **User** group contains **Profile** and **Experience**. Both are visible without backend permissions and render reference-aligned content.
- The **Workspace** group defines eight ordered entries (`General`, `DataModel`, `Layout`, `Members`, `Developers`, `Apps`, `AI`, `Communication`). Only **DataModel** has live metadata-driven content; other entries remain placeholders or unimplemented leaves.
- The **Other** group holds **Community** (no permissions required) and **Roles** (allowed by the `ROLES` flag but not shown in normal navigation). Community renders links to external channels and partner resources; Roles does not currently have a dedicated renderer.

Members/Roles/API keys/General still represent available-but-unavailable states rather than finished editors. Profile and Experience provide real current-user data and local theme persistence; Data Model reflects active workspace objects; Community and Developers are reference-aligned shells.

## Settings Model and Grouping
The canonical domain model lives in the shared front-core crate under `SettingsGroup` and `SettingsSection`. Every settings leaf declares one variant per product area, its label, route, group membership, numeric navigation order, icon name, and optional access rule.

| Group | Purpose |
|---|---|
| `User` | Personalized user experience controls exposed regardless of workspace permissions. |
| `Workspace` | Workspace-scoped configuration panels gated by feature flags such as object, role, member, application, AI, layout, and connected-account permissions. |
| `Other` | Auxiliary destinations where Community has no gate and Roles is registered but not placed in sidebar navigation because it lacks `nav_order`. |

The enum exposes exactly 3 groups and 12 section variants:

```mermaid
graph TB
    User["SettingsGroup::User<br/>Profile, Experience"] --> Profile["Profile /settings/profile"]
    User --> Experience["Experience /settings/experience"]
    Workspace["SettingsGroup::Workspace<br/>General, DataModel, Layout, Members, Developers, Apps, AI, Communication"] --> General["General /settings/general"]
    Workspace --> DataModel["DataModel /settings/objects"]
    Workspace --> Layout["Layout /settings/layout"]
    Workspace --> Members["Members /settings/members"]
    Workspace --> Developers["Developers /settings/developers"]
    Workspace --> Apps["Applications /settings/applications"]
    Workspace --> Ai["AI /settings/ai"]
    Workspace --> Communication["Communications /settings/communications"]
    Other["SettingsGroup::Other"] --> Community["Community /settings/community"]
    Other --> Roles["Roles /settings/roles (no nav_order)"]
```

Each section maps:

- A stable string identifier used for route parsing.
- A label presented in the navigation and page header.
- A normalized `/settings/<leaf>` route.
- A `SettingsGroup`.
- An optional numeric `nav_order` per group.
- A Tabler-style icon name.
- An optional `PermissionFlag` through `SettingsAccessRule`.

**Diagram sources**
- [access_context.rs:153-251](file://rust/crates/front-core/src/access_context.rs#L153-L251)
- [access_context.rs:254-301](file://rust/crates/front-core/src/access_context.rs#L254-L301)

**Section sources**
- [access_context.rs:153-323](file://rust/crates/front-core/src/access_context.rs#L153-L323)

## Entry Point and Route Resolution
`SettingsPage` is the main component for the whole settings area. Its responsibilities are:

1. Read route parameters.
2. Subscribe to authentication state through `AuthState`.
3. Load the current user via GraphQL metadata endpoint.
4. Convert the response into `PermissionContext`.
5. Compute allowed sections from permission flags and client configuration.
6. Resolve the requested section against those allowed sections.
7. Navigate when needed so the URL always represents an accessible section.
8. Render either loading, error, or a matched section leaf.
9. Render the Developers tab bar only on the Developers section.

Route resolution occurs in two related functions:

| Function | Role |
|---|---|
| `parse_settings_section` | Extracts the first path segment after `/settings/` and maps it to a `SettingsSection`. Unknown segments return `None`. |
| `resolve_settings_section` | Attempts to parse the rest, filters it by permission/feature rules, falls back to the first allowed section, and defaults to `Experience` if nothing is allowed. |

Importantly, redirect logic runs inside an effect that skips while loading remains true. This prevents premature navigation before the initial auth load stabilizes and keeps the "Opening settings…" status until a resolved section can be confirmed.

```mermaid
flowchart TD
    Start["Route changes"] --> Params["Read URL params"]
    Params --> Parse["Parse first segment into SettingsSection"]
    Parse --> Access["Load currentUser + PermissionContext"]
    Access --> Allowed["Compute allowed sections"]
    Allowed --> Resolve{"Requested section allowed?"}
    Resolve -->|Yes| Show["Render requested section"]
    Resolve -->|No| Redirect["Navigate to first allowed section"]
    Redirect --> Show
```

**Diagram sources**
- [settings.rs:23-59](file://rust/crates/front-app/src/settings.rs#L23-L59)
- [settings.rs:69-137](file://rust/crates/front-app/src/settings.rs#L69-L137)

**Section sources**
- [settings.rs:23-200](file://rust/crates/front-app/src/settings.rs#L23-L200)

## Navigation Groups and Sidebar
The settings sidebar is built by filtering all defined sections against the current permissions and then grouping them by `SettingsGroup::ALL`: User, Workspace, Other. Within each group, entries are sorted by `nav_order`; entries without a numeric order — notably Roles — are omitted from the generated list. Icons resolve through `SettingsSection::nav_icon()` using the `front_ui` Icon component at 16px size, and labels come from `SettingsSection::label()`.

The sidebar is split between a navigation column and a content column. Each group renders a `<div class="settings-nav-group">` with a group label and ordered items. The `Other` group adds a footer containing:

- A link to `https://docs.nudgecrm.com` opened in a new tab with `target="_blank"` and `rel="noreferrer"`.
- A **Logout** button that triggers authenticated sign-out.

All settings navigation entries use exact matching through Leptos router props, so they highlight only when their route matches exactly.

| Group | Visible Entries | Notes |
|---|---|---|
| User | Profile, Experience | No permissions required; always ordered first. |
| Workspace | General, DataModel, Layout, Members, Developers, Applications, AI, Communications | Each is associated with a permission flag except where the model differs from this build's implementation state. |
| Other | Community, Documentation footer, Logout action | `Community` has no permission requirement; `Roles` is allowed conditionally but has no `nav_order`, so it is not rendered normally. |

**Section sources**
- [settings.rs:43-60](file://rust/crates/front-app/src/settings.rs#L43-L60)
- [settings.rs:152-200](file://rust/crates/front-app/src/settings.rs#L152-L200)
- [access_context.rs:153-323](file://rust/crates/front-core/src/access_context.rs#L153-L323)

## Section Rendering and Content Columns
After computing the current section, `SettingsPage` renders two visual layers:

1. A settings page header with breadcrumb group navigation and the section label.
2. A developer tab bar sibling when the resolved section is `Developers`.
3. A `div.settings-leaf` container holding errors, loaded sections, and fallback status text.

Matching behavior:

| Condition | Behavior |
|---|---|
| Error is set | Renders a `record-error` alert with the access-loading message. |
| Currently `Experience` | Renders `ExperienceSettings`. |
| Still loading | Renders `record-loading` with "Loading settings...". |
| Valid section resolved | Matches `Profile` → `ProfileSettings`, `DataModel` → `DataModelSettings`, `Community` → `CommunitySettings`, `Developers` → `DevelopersSettings`. |
| Unhandled variant | Renders `UnavailableSettings`. |
| No current section | Renders `record-loading` with "Opening settings...". |

The Developers tab bar is inserted as a sibling of the 760px leaf, not inside it: the tab view wraps the leaf output, and then the leaf element follows in the same `section.settings-content`. This makes the tab bar a top-level control aligned with the rest of the developers shell, while leaves continue to mount inside `settings-leaf`.

```mermaid
flowchart TD
    Resolved["Resolved SettingsSection"] --> Header["Breadcrumb + section title"]
    Header --> DevTabs{"Developers?"}
    DevTabs -->|Yes| Tabs["DevelopersTabs"]
    DevTabs -->|No| Leaf["settings-leaf"]
    Tabs --> Leaf
    Leaf --> Matched{"Matched branch?"}
    Matched -->|Profile| Profile["ProfileSettings"]
    Matched -->|DataModel| DataModel["DataModelSettings"]
    Matched -->|Experience| Experience["ExperienceSettings"]
    Matched -->|Community| Community["CommunitySettings"]
    Matched -->|Developers| DevelopersShell["DevelopersSettings"]
    Matched -->|Others| Unavailable["UnavailableSettings"]
```

**Diagram sources**
- [settings.rs:152-200](file://rust/crates/front-app/src/settings.rs#L152-L200)

**Section sources**
- [settings.rs:152-200](file://rust/crates/front-app/src/settings.rs#L152-L200)

## Profile Section
The Profile section presents the current user's personal information using a sectioned layout consistent with the reference. It is primarily read-only presentation; actions may point elsewhere or remain placeholders.

It consists of seven sections:

| Subsection | Content | Control State |
|---|---|---|
| Picture | Preview placeholder with upload/remove buttons and support guidance. | Display-only UI; does not call a file upload API. |
| Name | First name and last name inputs with placeholder values. | Input elements bound to current user strings but not submitted here. |
| Email | Account email address. | Readonly input with an edit action button that is display-only in this snapshot. |
| Two Factor Authentication | Security description plus a card navigating to `/settings/profile/two-factor-authentication/TOTP`. | Navigation placeholder; TOTP wiring is outside the profile shell. |
| Change Password | Description and action button. | Display-only. |
| Devices | Description listing devices with active sessions. | Loads a session ladder using a `currentUserSessions` selection on the metadata endpoint, with an optimistic shell fallback when the operation has not yet completed. |
| Danger zone | Account deletion warning and delete button. | Display-only destructive control. |

The helper function `profile_field` reads a JSON field from the current user and returns an empty string instead of `null`, avoiding stray null-like output in the DOM. When the current user context is unavailable, the section reports that profile information cannot be loaded.

### Calendar Start Day in Formats and Profile Wire Contract
The richer current-user wire includes `calendarStartDay`. In the Profile leaf capture, the expected shape lists `calendar-start-day` as one of the measured fields alongside `time-zone`, `date-format`, `time-format`, and `number-format`. In the Experience formats section, the code accepts the full Twenty wire contract:

- Numeric Monday-based integers `0`, `1`, or `6`.
- Enum strings such as `MONDAY`, `SUNDAY`, or `SATURDAY`.
- Any unknown value, including `7` and `null`, is classified as the SYSTEM case, which causes the Formats row to render the Intl weekInfo-based reference copy instead of attempting to guess a localized weekday label.

This distinction matters: Profile captures record the presence of the calendar start day field, while Experience formats perform the actual conversion to a readable system label. Unsupported calendar start day values intentionally do not crash or substitute ad-hoc weekday names; they fall back to the system-detected label produced by the browser locale.

```mermaid
flowchart TD
    RawValue["Wire `calendarStartDay`"] --> Check{"Numeric 0/1/6?"}
    Check -->|Yes| Map["Map to weekday label"]
    Check -->|No| StringCheck{"Enum MONDAY/SUNDAY/SATURDAY?"}
    StringCheck -->|Yes| MapString["Map enum string to weekday label"]
    StringCheck -->|No| System["Treat 7/null/unknown as SYSTEM case<br/>render Intl weekInfo-based reference copy"]
    Map --> FormatField["Formats section Calendar start day"]
    MapString --> FormatField
    System --> FormatField
    Map --> ProfileWire["Profile wire captures calendar-start-day field"]
    MapString --> ProfileWire
    System --> ProfileWire
```

**Diagram sources**
- [settings.rs:1332-1468](file://rust/crates/front-app/src/settings.rs#L1332-L1468)
- [nudge-settings-profile.json:3581-3732](file://rust/parity/settings/leaf/nudge-settings-profile.json#L3581-L3732)

### Sessions Ladder
The session query selects `id`, `isImpersonating`, `isCurrent`, `userAgent`, `ipAddress`, `country`, `region`, `city`, and `lastActiveAt` from `currentUserSessions` on the Metadata endpoint. A scoped background task populates the reactive session list; when the token is absent, the effect aborts early, leaving the rows collection empty and letting the Profile section avoid rendering the DeviceSessionsCard.

Rows compute:

- City as primary place; region as fallback.
- Country name through `Intl.DisplayNames(region)` with a lowercase-en locale normalization.
- Relative time as "now", "half a minute ago", minutes, hours, days, months, or years, clamped to non-negative seconds since `lastActiveAt`.
- Labels from matching the user agent against Edge, Opera, Samsung Internet, Firefox, Chrome, and Safari families, combined with Android, iOS, Windows, macOS, Chrome OS, and Linux operating systems.
- A composite description of the form "Last active {relative}, {location} · {ipAddress}", omitting location or IP parts that are empty.

A session is considered impersonated when `isImpersonating` is truthy and current when `isCurrent` is truthy. Impersonation gets an orange `device-session-status-orange` pill, the current device gets a turquoise `device-session-status-turquoise` pill, and inactive sessions receive a "More options" menu button. When both the current session and another session exist, the card also offers a static "Log out all other devices" button.

```mermaid
flowchart TD
    AuthToken["Authenticated token"] --> Sessions["CURRENT_USER_SESSIONS_QUERY"]
    Sessions --> Rows["currentUserSessions array"]
    Rows --> RowsFilter{"Any sessions?"}
    RowsFilter -->|No| Empty["Omit DeviceSessionsCard"]
    RowsFilter -->|Yes| Card["DeviceSessionsCard"]
    Card --> Row["DeviceSessionRow per session"]
    Row --> Label["Browser + OS label"]
    Row --> Time["Relative lastActiveAt"]
    Row --> Location["City/region + country displayName"]
    Row --> Status["Impersonation / This device / More options"]
    Row --> Actions["Conditional 'Log out all other devices'"]
```

**Diagram sources**
- [settings.rs:24-37](file://rust/crates/front-app/src/settings.rs#L24-L37)
- [settings.rs:113-144](file://rust/crates/front-app/src/settings.rs#L113-L144)
- [settings.rs:612-763](file://rust/crates/front-app/src/settings.rs#L612-L763)

**Section sources**
- [settings.rs:24-37](file://rust/crates/front-app/src/settings.rs#L24-L37)
- [settings.rs:113-144](file://rust/crates/front-app/src/settings.rs#L113-L144)
- [settings.rs:270-763](file://rust/crates/front-app/src/settings.rs#L270-L763)
- [settings.rs:1332-1468](file://rust/crates/front-app/src/settings.rs#L1332-L1468)
- [nudge-settings-profile.json:3581-3732](file://rust/parity/settings/leaf/nudge-settings-profile.json#L3581-L3732)

## Community Section
The Community section is a reference-aligned collection of external-facing cards without backend-dependent state. It has no `PermissionFlag` gate and is therefore always allowed through `section_allowed`.

It renders three `ProfileSection`s:

| Section | Content |
|---|---|
| Join the community | External links to Discord and X/Twitter. |
| Partners | External link to the partner listing. |
| Features | External link to release notes and a note about upcoming beta features. |

Cards use `SettingsLinkCard`, which wraps external targets in a safe anchor with `target="_blank"` and `rel="noreferrer"`. The component itself is a static presentation surface; there is no subscription to user membership, feed data, or server-driven options.

**Section sources**
- [access_context.rs:303-323](file://rust/crates/front-core/src/access_context.rs#L303-L323)
- [settings.rs:581-627](file://rust/crates/front-app/src/settings.rs#L581-L627)

## Experience Section
The Experience section manages appearance customization, interface language and scaling, default record-opening behavior, and regional formats. It consumes the richer current-user query through the shared `Option<Value>` user signal and exposes four reference-mapped sections: Appearance, Interface, Navigation, and Formats.

### Appearance choices
The Appearance section is a radio group exposing Light, Dark, and System themes.

- `AppearanceMode` distinguishes the three modes.
- Light writes `"light"` to localStorage key `nudge.theme`.
- Dark writes `"dark"`.
- System clears the stored value so the global scheme falls back to the browser preference.
- Each tile renders `appearance_segments(mode)` as preview tiles carrying semantic classes `appearance-segment-light`, `appearance-segment-dark`, or both for System.
- A disabled enterprise-only tile labeled **Salesfarce** carries an orange badge labeled **Enterprise only**.
- Theme selection mutates the global `Scheme` signal immediately; persistent storage and theme resolution are handled in this component.

The tile layout uses a 4-column grid and rounded previews constructed from `.appearance-tile`, `.appearance-preview`, and `.appearance-segment` styles under `settings-leaf.css`. The brand segment colors follow the palette defined in that stylesheet.

```mermaid
flowchart TD
    Select["Selected AppearanceMode"] --> Storage{"System?"}
    Storage -->|Light| WriteLight["Write 'light' to nudge.theme"]
    Storage -->|Dark| WriteDark["Write 'dark' to nudge.theme"]
    Storage -->|System| ClearTheme["Remove nudge.theme"]
    Select --> GlobalTheme["Set Scheme signal Light or Dark"]
    GlobalTheme --> AppApply["App applies document-level scheme"]
```

**Diagram sources**
- [settings.rs:549-579](file://rust/crates/front-app/src/settings.rs#L549-L579)
- [settings.rs:707-814](file://rust/crates/front-app/src/settings.rs#L707-L814)

The appearance tiles now use `var(--t-border-radius-md)` for their radius, matching the shared design token rather than the legacy `var(--t-border-radius-lg)` used previously. Preview tiles have an 80px height and rounded corners, and the inner `.appearance-preview` shares the same radius so the internal content is clipped consistently. Segment rows use `border-start-*` and `border-end-*` corner tokens so the leftmost segment rounds only its start-left and end-left edges and the rightmost segment rounds its end-right and start-right edges.

The `.appearance-content` inner block animates height and font-size between 56px and 61px and font sizes between 20px and 22px on hover. Reduced-motion users receive `transition: none` for both `.appearance-check` and `.appearance-content`, preserving accessibility for motion-sensitive clients. Per-corner radii come from the `.appearance-segment:first-child` and `.appearance-segment:last-child` rules plus the common `.appearance-segment` border-token rules.

```mermaid
flowchart TD
    Tile[".appearance-tile<br/>80px height + var(--t-border-radius-md)"] --> Preview[".appearance-preview<br/>clipped rounded preview"]
    Preview --> Segments[".appearance-segment × columns<br/>left/right sides rounded with start/end corner tokens"]
    Segments --> Inner[".appearance-content<br/>height/font-size transition + reduced-motion handling"]
```

**Diagram sources**
- [settings-leaf.css:434-567](file://rust/crates/front-app/assets/settings-leaf.css#L434-L567)

### Interface row
The Interface section presents the configured language and interface scale as non-editable fields:

| Field | Source | Behavior |
|---|---|---|
| Language | Current-user `locale` converted through the browser `Intl.DisplayNames` API | Defaults to `"en"` when absent; capitalizes the localized label. |
| Scale | Current-user `uiScale` mapped through `ui_scale_option` | Maps to Default, Smaller, Large, or Larger, combined with the corresponding percentage (`100%`, `90%`, `110%`, `120%`) using `join_option`. |

These values are intentionally displayed rather than edited directly from this row; they reflect richer current-user preference data.

### Navigation card and RecordOpenRow
The Navigation section lets users choose whether records open alongside the current page or on a full page. It renders the constant pairs `SIDE_PANEL` and `RECORD_PAGE` as rows within a bordered `.record-open-card` tile grid.

The selected option comes from the current-user setting `openRecordIn`. Before any persisted change completes, a local `RwSignal<Option<String>> choice` takes priority: the displayed selection is computed as `chosen.as_deref().unwrap_or(stored.as_str())`. Calling `on_select(value)` updates this local choice immediately, giving instant visual feedback while the broader save pipeline persists the actual value.

The old pattern of nesting clickable content inside a `<label>` paired directly with a radio is replaced by the following structure:

- Each `RecordOpenRow` is wrapped in a positioned div with CSS `isolation: isolate` and `position: relative`.
- The click target is an invisible `.record-open-action` overlay whose `inset: 0` and `z-index: 0` cover the row, delegating the selection event through the row's callback.
- An explicit `id` of the form `record-open-in-{preview}` is generated and assigned to the hidden radio input.
- The input receives an `on:change` handler calling `on_select.run(value)` and a shared `name="open-record-in-preference"` attribute so radio behavior works correctly across both rows.
- A visually controlled `.record-open-radio[data-checked]` indicator contains `.record-open-radio-dot`.
- The visible header, media canvas, title, description, and radio indicator remain inside a nested `.record-open-header`.

```mermaid
flowchart TD
    UserClick["Click anywhere in record-open-row"] --> Overlay[".record-open-action<br/>inset=0 z-index=0"]
    Overlay --> Callback["on_select callback"]
    Callback --> Choice["Local choice signal<br/>selected before persisting"]
    Choice --> Radio["Hidden radio input<br/>explicit id + onChange"]
    Choice --> Visual[".record-open-radio[data-checked]"]
```

**Diagram sources**
- [settings.rs:1158-1270](file://rust/crates/front-app/src/settings.rs#L1158-L1270)

The record-open card itself is a bounded grid with `border: 1px solid var(--t-border-color-medium)`, `border-radius: var(--t-border-radius-md)`, and an overflow-hidden root. Rows share a 16px rounded control style via `.record-open-control`, `.record-open-radio`, and `.record-open-dot`, and the row hover state switches the card background through a `--card-section-background-color` custom property while the invisible action layer preserves pointer events.

Key styles include:

| Element | Behavior |
|---|---|
| `.record-open-card` | Bordered tile container with `var(--t-border-radius-md)` and hidden overflow. |
| `.record-open-row` | Block row with `isolation: isolate`, `position: relative`, padding, background, and pointer cursor. |
| `.record-open-row:not(:last-child)` | Divider between rows. |
| `.record-open-action` | Transparent absolute overlay covering the row to make the entire row clickable. |
| `.record-open-media` | Small preview canvas holding side-panel mock or full-page diagonal-arrow icon. |
| `.record-open-header` | Flex header combining media, text, and radio control. |
| `.record-open-radio` | Visual radio ring driven by `data-checked`. |
| Hover state | Sets transparent background for the row through the custom property on hover. |

A residual difference observed in parity comparison is that some reference screenshots show a small top offset for this section that the measured geometry records as shifted in the Nudge version versus the 2.61.0 reference.

```mermaid
flowchart TD
    Card[".record-open-card<br/>bordered tile grid"] --> Row1[".record-open-row<br/>side panel"]
    Card --> Row2[".record-open-row\n(full page)"]
    Row1 --> Action[".record-open-action overlay"]
    Row2 --> Action
    Action --> LocalChoice["Local choice signal"]
    LocalChoice --> Persisted["Persisted openRecordIn value"]
```

**Diagram sources**
- [settings.rs:1158-1270](file://rust/crates/front-app/src/settings.rs#L1158-L1270)
- [settings-leaf.css:635-716](file://rust/crates/front-app/assets/settings-leaf.css#L635-L716)

### Formats section
The Formats section shows time zone, date format, time format, number format, and calendar start day. These values draw from two sources:

1. The current-user preferred values stored in the richer user object.
2. Browser/system detection through `detect_system_preferences()` and `effective_preferences()`.

A stored system-setting flag (`timeZone`, `dateStringFormat`, `timeFormat`, `numberFormat`, `calendarStartDay`) determines whether the label should display the explicit value or combine a category label with the system-detected example. Helper functions centralize this behavior:

| Helper | Responsibility |
|---|---|
| `is_system_setting` | Treats an empty or case-insensitive `system` value as a system-derived preference. |
| `join_option` | Concatenates a human category with an example using the `·` separator. |
| `effective_preferences` | Builds a snapshot of detected system locale, time zone, hour mode, date order, number separators, and calendar week-start. |
| `snapshot_zone` | Uses `Intl.DateTimeFormat` to compute month/day/year/hour/minute/GMT offset and optional named time zone for the active zone. |
| `browser_locale` | Reads `navigator.language` and falls back to `en-US`. |
| `detect_hour12` | Derives 12-hour vs 24-hour preference from the resolved browser locale. |
| `detect_date_format` | Inspects `formatToParts` order to distinguish `YEAR_FIRST`, `DAY_FIRST`, or `MONTH_FIRST`. |
| `detect_number_format` | Infers commas/dot, spaces/comma, dots/comma, or apostrophe/dot from number formatter output. |
| `detect_calendar_start_day` | Queries `Locale.weekInfo.firstDay`, falling back to Sunday. |

For the **calendar start day** specifically, the implementation accepts the wider Twenty-compatible wire:

| Value Shape | Result |
|---|---|
| Numeric `0` | Maps to the ISO-monday weekday representation. |
| Numeric `1` | Maps to the ISO-sunday weekday representation. |
| Numeric `6` | Maps to the ISO-saturday weekday representation. |
| Enum string `MONDAY` | Maps to the Monday label. |
| Enum string `SUNDAY` | Maps to the Sunday label. |
| Enum string `SATURDAY` | Maps to the Saturday label. |
| `7`, `null`, or any other unsupported value | Falls back to the SYSTEM case, which renders the Intl weekInfo-based reference copy rather than fabricating a weekday label. |

Supported numeric weekdays correspond to the ISO-like positions used by the source contract, while supported enum strings allow a more expressive wire from Twenty. If the value belongs neither to the accepted numeric nor accepted enum set, the formats section treats it as "use system" and delegates to `Locale.weekInfo.firstDay`.

```mermaid
flowchart TD
    Stored["Stored calendarStartDay"] --> IsNumber{"Parsed integer equals 0, 1, or 6?"}
    IsNumber -->|Yes| NumMap["Map to weekday label"]
    IsNumber -->|No| IsEnum{"Equals MONDAY, SUNDAY, or SATURDAY?"}
    IsEnum -->|Yes| EnumMap["Map to weekday label"]
    IsEnum -->|No| SystemFallback["SYSTEM fallback<br/>Intl weekInfo-based reference copy"]
    NumMap --> Final["Formats row label"]
    EnumMap --> Final
    SystemFallback --> Final
```

**Diagram sources**
- [settings.rs:1332-1468](file://rust/crates/front-app/src/settings.rs#L1332-L1468)

This means a user who chooses "Use system settings" sees expected examples derived from the actual runtime environment, not just the configured field name.

```mermaid
flowchart TD
    User["Current user settings"] --> Effective["effective_preferences()"]
    Effective --> Intl["Browser Intl detection"]
    Intl --> Snapshot["TimeZone snapshot<br/>hour12/date/time/number/calendar"]
    User --> Labels["Explicit stored labels or<br/>join_option('System settings', system value)"]
    Snapshot --> Labels
    Labels --> FormatFields["Time zone / Date / Time / Number / Calendar start day"]
```

**Diagram sources**
- [settings.rs:841-1081](file://rust/crates/front-app/src/settings.rs#L841-L1081)

### Experience rendering and structure
The full `ExperienceSettings` component composes these concerns:

1. Reads the global `Scheme` signal.
2. Initializes local `AppearanceMode` from localStorage and `resolve_appearance_mode`.
3. Applies theme selection by writing local storage and updating the global theme signal.
4. Renders `AppearanceChoice` tiles plus `EnterpriseChoice`.
5. Renders `InterfaceFields` with Language and Scale.
6. Renders `NavigationFields` as a record-opening selector card.
7. Renders `FormatFields` with the enriched, system-aware labels and calendar-start-day wire handling.

Reference parity evidence confirms that the redesigned Experience leaf now includes the measured four-section wire — Appearance choices, Interface row, Navigation card, and Formats section — and carries an Enterprise-only card. The experience leaf node count is 49 for the reference and 49 for Nudge, marking this port as closed. Remaining deltas documented in `leaf-diff.md` and `leaf-diff.json` are structural mismatches limited to one missing calendar-start-day text label, a Monday vs Sunday localization mismatch, styling differences across headings, labels, and radio inputs, positioning shifts, border-radius differences, color variations, spacing adjustments, and visually hidden radio input coordinates.

```mermaid
flowchart TD
    Experience["ExperienceSettings"] --> Appearance["Appearance section<br/>Light/Dark/System + Enterprise"]
    Experience --> Interface["Interface section<br/>Language + Scale"]
    Experience --> Navigation["Navigation section<br/>Side panel / Full page"]
    Experience --> Formats["Formats section<br/>TimeZone / Date / Time / Number / Calendar start day"]
    Formats --> System["System detection<br/>Intl DateTimeFormat / Locale / NumberFormat"]
    Formats --> Calendar["Calendar start day<br/>numeric 0/1/6, enum, SYSTEM fallback"]
    Navigation --> RecordOpenRow["RecordOpenRow\ninstant-local-choice + invisible-overlay row"]
```

**Diagram sources**
- [settings.rs:707-814](file://rust/crates/front-app/src/settings.rs#L707-L814)
- [settings.rs:1158-1270](file://rust/crates/front-app/src/settings.rs#L1158-L1270)
- [settings.rs:841-1081](file://rust/crates/front-app/src/settings.rs#L841-L1081)
- [settings.rs:1332-1468](file://rust/crates/front-app/src/settings.rs#L1332-L1468)
- [leaf-diff.md:1-57](file://rust/parity/settings/leaf/leaf-diff.md#L1-L57)
- [leaf-diff.json](file://rust/parity/settings/leaf/leaf-diff.json)
- [nudge-settings-experience.json](file://rust/parity/settings/leaf/nudge-settings-experience.json)
- [settings-leaf.css:434-716](file://rust/crates/front-app/assets/settings-leaf.css#L434-L716)

**Section sources**
- [settings.rs:497-814](file://rust/crates/front-app/src/settings.rs#L497-L814)
- [settings.rs:841-1081](file://rust/crates/front-app/src/settings.rs#L841-L1081)
- [settings.rs:1158-1270](file://rust/crates/front-app/src/settings.rs#L1158-L1270)
- [settings.rs:1332-1468](file://rust/crates/front-app/src/settings.rs#L1332-L1468)
- [leaf-diff.md:1-57](file://rust/parity/settings/leaf/leaf-diff.md#L1-L57)
- [leaf-diff.json](file://rust/parity/settings/leaf/leaf-diff.json)
- [nudge-settings-experience.json](file://rust/parity/settings/leaf/nudge-settings-experience.json)
- [settings-leaf.css:434-716](file://rust/crates/front-app/assets/settings-leaf.css#L434-L716)

## Data Model Section
The Data Model section lists active workspace objects and demonstrates the primary pattern for a workspace-backed settings panel.

Its responsibilities are:

1. Subscribe to `WorkspaceMetadata.revision`.
2. Guard loads with authentication token presence.
3. Load metadata asynchronously through `spawn_scoped`.
4. Filter inactive objects out.
5. Render loading, error, the empty placeholder, or an object list.
6. Intercept nested routes under `/settings/objects/:plural/validation-rules` and delegate to the validation rules route when applicable.

Object rows iterate through a keyed loop so metadata cache updates rerender individual rows reactively. Each row links to the object's plural route and to its validation rules path. The object label prefers `label_plural` and falls back to `name_plural`.

When there are no active objects, the component renders `SettingsEmptyPlaceholder` with **"No active objects are available."**. This is a valid empty-data state, not an error.

```mermaid
flowchart TD
    Revision["Metadata revision changes"] --> Load["Load workspace metadata"]
    Load --> Objects["Filter active objects"]
    Objects --> Count{"Any active objects?"}
    Count -->|Yes| List["Object rows and validation rules route"]
    Count -->|No| Empty["SettingsEmptyPlaceholder"]
    Load --> Error["Report fetch error"]
```

**Diagram sources**
- [settings.rs:376-579](file://rust/crates/front-app/src/settings.rs#L376-L579)

**Section sources**
- [settings.rs:376-579](file://rust/crates/front-app/src/settings.rs#L376-L579)

## Developers Tabs and Placeholders
The Developers section belongs to the `API_KEYS_AND_WEBHOOKS` workspace flag, but the currently shipped `DevelopersSettings` component is a reference-aligned shell rather than a fully wired editor. It renders:

- A hero cover area for the API demo video.
- A tab bar whose tabs are siblings of the leaf content.
- A Documentation picker allowing Schema and API selection, with a Launch button that is present-only.
- An API Keys table header with name, role, and expiration columns.
- A create API key action linking to `/settings/developers/apis/new`.

The `DevelopersTabs` component is defined separately from `DevelopersSettings` and mounted in `SettingsPage` only when the resolved section equals `SettingsSection::Developers`. The four tabs are:

| Tab | Route | Icon |
|---|---|---|
| API | `/settings/developers` | `code` |
| Webhooks | `/settings/developers/webhooks` | `webhook` |
| Apps | `/settings/developers/apps` | `apps` |
| CLI | `/settings/developers/cli` | `terminal` |

The unit test asserts that the first tab is active, every href starts with `/settings/developers`, icons are non-empty, and only the root Developer route activates the first tab.

Other settings leaves remain placeholders in this snapshot. Their route exists, they are permission-gated according to the model, and matching an unsupported leaf renders `UnavailableSettings`.

| Section | Status |
|---|---|
| General | Available as route, gated by `WORKSPACE`; renders `UnavailableSettings`. |
| Layout | Available as route, gated by `LAYOUTS`; renders `UnavailableSettings`. |
| Members | Available as route, gated by `WORKSPACE_MEMBERS`; renders `UnavailableSettings`. |
| Developers | Registered tab bar and shell; no backend-backed tables wired yet. |
| Applications | Available as route, gated by `APPLICATIONS`; renders `UnavailableSettings`. |
| AI | Available as route, gated by `AI`; renders `UnavailableSettings`. |
| Communication | Available as route, gated by `CONNECTED_ACCOUNTS`; renders `UnavailableSettings`. |
| Community | Allowed without permission but has no permission gate because it is auxiliary. |
| Roles | Allowed conditionally by `ROLES` but not shown in navigation and has no dedicated renderer. |

This distinction matters for parity tracking: a route being modeled and permission-gated does not mean the corresponding editor is implemented.

**Section sources**
- [access_context.rs:303-323](file://rust/crates/front-core/src/access_context.rs#L303-L323)
- [settings.rs:629-744](file://rust/crates/front-app/src/settings.rs#L629-L744)
- [settings.rs:746-812](file://rust/crates/front-app/src/settings.rs#L746-L812)

## Security, Sign-Out, and External Documentation
Two separate security concerns appear in the Settings UI:

1. **Authentication gating:** If there is no token, `load_current_user` sets an "Authentication required" error, clears permissions/user, and stops navigation attempts until authentication resolves. Most workspace sections require explicit permission flags.
2. **Sign-out navigation:** The Other-group footer provides a logout button that calls `AuthState::sign_out`, clears stored token/workspace/user state, and navigates to `/welcome`. The same group also includes a Documentation link opening the external documentation site safely.

Important distinction: clicking Logout clears frontend state and redirects to Welcome, but it does not explicitly invoke any backend logout endpoint beyond what `AuthState.sign_out` already performs. Clients requiring server-side session invalidation should audit whether additional logout requests are necessary.

External links use the safety pattern: new-tab `target="_blank"` plus `rel="noreferrer"` for the documentation link, and `window.open_with_url_and_target_and_features` with a `noreferrer` target for the Developers hero video.

```mermaid
flowchart LR
    Click["Click Logout"] --> SignOut["AuthState.sign_out()"]
    SignOut --> Clear["Clear token, workspaceId, user state"]
    SignOut --> Welcome["Navigate to /welcome"]
    Docs["Click Documentation"] --> External["Open https://docs.nudgecrm.com\nin new tab"]
```

**Diagram sources**
- [settings.rs:152-173](file://rust/crates/front-app/src/settings.rs#L152-L173)
- [settings.rs:207-224](file://rust/crates/front-app/src/settings.rs#L207-L224)
- [app.rs:77-83](file://rust/crates/front-app/src/app.rs#L77-L83)

**Section sources**
- [settings.rs:152-200](file://rust/crates/front-app/src/settings.rs#L152-L200)
- [settings.rs:207-224](file://rust/crates/front-app/src/settings.rs#L207-L224)
- [settings.rs:819-845](file://rust/crates/front-app/src/settings.rs#L819-L845)
- [app.rs:77-83](file://rust/crates/front-app/src/app.rs#L77-L83)

## Leaf Container and Cover Image Support
Each settings leaf renders inside the page-level `<div class="settings-leaf">` container governed by `settings-leaf.css`. That container fixes the content width to 760px, centers it, and supplies the vertical gap and padding that define the leaf layout rhythm. Individual feature components own their own visual shell, but leaves that need a self-contained "cover image" slot now prefer the shared `SettingsEmptyPlaceholder` container over rolling their own empty wrappers.

`SettingsEmptyPlaceholder` is a reusable component with two props:

| Prop | Type | Meaning |
|---|---|---|
| `children` | `Children` | The body content, typically an explanatory sentence. |
| `align` | `Option<&'static str>` | Optional alignment marker passed as the HTML `data-align` attribute. |

It renders a wrapper `<div class="settings-empty-placeholder" data-align=...>` whose default alignment is `center` when callers omit the value. Because `data-align` is propagated to the DOM, parity captures can match and compare this marker independently of textual content, and future CSS can position a leaf cover illustration differently for values such as `left` or `right`.

Only `DataModelSettings` currently exercises the wrapper: when the filtered workspace metadata yields zero active objects, it renders `SettingsEmptyPlaceholder` with the message **"No active objects are available."**, distinguishing an empty-data state from a failure. Errors still render through the generic `record-error` alert instead of this wrapper, because an authentication or fetch error is semantically different from "the feature is enabled but has no rows".

The cover-image capability is deliberately decoupled from the component's text: the parity harness measures the `settings-empty-placeholder` node itself, its computed styles, its geometry, and its `data-align` marker, then compares the captured results against twenty reference fixtures under `rust/parity/settings/leaf/{nudge-settings-community.json,nudge-settings-developers.json,nudge-settings-experience.json,nudge-settings-profile.json}`. Those files carry the per-leaf measurement records used to track visual drift during the settings leaf port, while `reference-settings-*.json` holds the Twenty baseline.

```mermaid
flowchart TD
    DataModel["DataModelSettings"] --> Decision{"Any active objects?"}
    Decision -->|No| Placeholder["SettingsEmptyPlaceholder\n<div class=\"settings-empty-placeholder\"\ndata-align=\"center\">"]
    Decision -->|Yes| List["Object rows + validation rules"]
    Placeholder --> Capture["Parity harness captures\ncontainerClass + data-align + geometry"]
    Capture --> Compare["Compare against reference-settings-*.json"]
```

**Diagram sources**
- [settings.rs:1746-1749](file://rust/crates/front-app/src/settings.rs#L1746-L1749)
- [settings.rs:2006-2016](file://rust/crates/front-app/src/settings.rs#L2006-L2016)
- [settings-leaf.css:80-95](file://rust/crates/front-app/assets/settings-leaf.css#L80-L95)

**Section sources**
- [settings.rs:1746-1749](file://rust/crates/front-app/src/settings.rs#L1746-L1749)
- [settings.rs:2006-2016](file://rust/crates/front-app/src/settings.rs#L2006-L2016)
- [settings-leaf.css:80-95](file://rust/crates/front-app/assets/settings-leaf.css#L80-L95)

## Leaf Capture and Reference Rhythm
The repository ships capture and diff tools for comparing individual settings leaves against the reference. The harnesses reside at:

- `rust/tools/capture-settings-leaf.mjs`
- `rust/tools/diff-settings-leaf.mjs`
- Expected artifacts directory: `rust/parity/settings/leaf/`

The capture tool selects the page origin from either a Nudge auth token file or a credentials file, authenticates, waits for settings navigation elements to exist, navigates to requested routes, measures computed style, geometry, roles, aria attributes, classes, links, inputs, and headings, then writes JSON and PNG snapshots into `rust/parity/settings/leaf/`. The default screen override uses width 1440; the leaf extractor favors elements whose computed `maxWidth` equals `760px` as the settings content container.

The diff tool compares captured JSON files by leaf node shape, text, input type, href, padding, gap, font properties, border radius, transform, letter spacing, width, height, horizontal offset, and vertical offset. It writes:

- `rust/parity/settings/leaf/leaf-diff.json`
- `rust/parity/settings/leaf/leaf-diff.md`

The default routes exercised by the diff tool are `settings-profile`, `settings-community`, and `settings-experience`.

```mermaid
flowchart TD
    Harness["capture-settings-leaf.mjs"] --> Browser["Headless Chrome for Testing"]
    Browser --> Auth["Authenticate route"]
    Auth --> Navigate["Navigate to requested routes"]
    Navigate --> Measure["Extract DOM, styles, geometry, aria"]
    Measure --> Artifacts["Write .json and .png to rust/parity/settings/leaf/"]
    Diff["diff-settings-leaf.mjs"] --> Compare["Compare leafModel, container styles, rects"]
    Compare --> Report["Write leaf-diff.json and leaf-diff.md"]
```

**Diagram sources**
- [capture-settings-leaf.mjs:1-198](file://rust/tools/capture-settings-leaf.mjs#L1-L198)
- [diff-settings-leaf.mjs:1-97](file://rust/tools/diff-settings-leaf.mjs#L1-L97)

**Section sources**
- [capture-settings-leaf.mjs:1-198](file://rust/tools/capture-settings-leaf.mjs#L1-L198)
- [diff-settings-leaf.mjs:1-97](file://rust/tools/diff-settings-leaf.mjs#L1-L97)

## Adding a New Section or Category
To add or modify a settings entry, update the canonical definitions in `front-core` and wire a renderer in the frontend:

1. Add the section variant to `SettingsSection` if it is a new product area.
2. Assign it to `User`, `Workspace`, or `Other`.
3. Define `as_str`, `label`, and `route` so the route parser recognizes the leaf.
4. Define `nav_icon` for the sidebar visualization.
5. Define `nav_order` within the group to stabilize position; omit it when the section must not appear in generated navigation.
6. Provide `access_rule()` only when backend permissions or feature flags gate the section.
7. Add a dedicated rendering branch in `SettingsPage` for live content, or allow the section to fall through to `UnavailableSettings`.
8. For data-backed lists, prefer `SettingsEmptyPlaceholder` when the feature is logically enabled but has no rows; supply `data-align` when the cover illustration or layout requires a specific orientation.
9. Add unit tests asserting routing, allowed visibility, group order, and rendering.
10. Verify that the route resolves without prematurely redirecting during the initial load.
11. Use `capture-settings-leaf.mjs` and `diff-settings-leaf.mjs` to measure reference rhythm for the new leaf under the `rust/parity/settings/leaf/` artifact directory.

For workspace-wide features tied to external services, reuse existing permission flags such as `WORKSPACE_MEMBERS`, `ROLES`, `APPLICATIONS`, `API_KEYS_AND_WEBHOOKS`, `DATA_MODEL`, `LAYOUTS`, `AI`, or `CONNECTED_ACCOUNTS` rather than creating ad-hoc checks. If a feature can be independently controlled by the client, reuse the `required_feature` mechanism on `SettingsAccessRule`.

When adding settings that accept values from an upstream wire, treat raw wire values as potentially incomplete: map known numeric and enum values explicitly, and fall back to a documented system/default case for unsupported values rather than assuming an interpretation. The current `calendarStartDay` handling is the relevant example for this pattern.

## Dependency and State Flow
The Settings subsystem is reactive but layered:

```mermaid
graph TB
    App["App bootstrap<br/>theme, contexts"] --> Router["Leptos Router"]
    Router --> Page["SettingsPage"]
    Page --> Auth["AuthState<br/>token/workspace/user"]
    Page --> Access["WorkspaceAccess<br/>permissions + config"]
    Access --> Permissions["PermissionContext"]
    Access --> ClientConfig["ClientConfig<br/>feature flags"]
    Page --> Profile["ProfileSettings"]
    Page --> Experience["ExperienceSettings"]
    Page --> DataModel["DataModelSettings"]
    Page --> Community["CommunitySettings"]
    Page --> Developers["DevelopersSettings"]
    DataModel --> Metadata["WorkspaceMetadata<br/>active objects"]
    Experience --> Theme["Global Scheme signal"]
    Developers --> Tabs["DevelopersTabs"]
```

Key flows:

- **Authentication flow:** `SettingsPage` watches auth state, loads the user, populates `WorkspaceAccess.permissions`, and waits for loading to complete before attempting route redirection.
- **Permission flow:** `SettingsSection::access_rule()` maps sections to `PermissionFlag`; `SettingsAccessRule::allows` combines those flags with an optional client-config feature requirement.
- **Theme flow:** `ExperienceSettings` mutates a global signal and localStorage; `App` initializes theme from storage and applies document-level scheme classes.
- **Data Model flow:** `DataModelSettings` reacts to metadata revision, reloads active objects, and renders either rows or `SettingsEmptyPlaceholder`.
- **Community flow:** Purely external links without backend dependencies.
- **Developers flow:** Tabs are rendered as siblings of the leaf, and the settings shell provides static pickers, table headers, and outbound links.
- **Experience-system detection flow:** `effective_preferences()` derives system language, date order, time format, number format, timezone, and calendar-start-day through `Intl` APIs, then merges current-user overrides into formatted display labels.
- **Experience-navigation interaction flow:** Local `choice` signals prioritize immediate visual selection over persisted `openRecordIn` values for record-open rows.
- **Profile-sessions flow:** `ProfileSettings` spawns a scoped request for `currentUserSessions` and displays an optimistic shell, mapping user-agent and location metadata into rows with status pills and a relative-last-active ladder.
- **Calendar-start-day wire flow:** Accepted numeric `0`/`1`/`6` and enum strings map to weekday labels; unknown values including `7` and `null` produce the SYSTEM fallback rendered through Intl weekInfo.
- **Empty-state flow:** `DataModelSettings` renders `SettingsEmptyPlaceholder` when the active-object filter produces an empty vector; the wrapper supplies `settings-empty-placeholder` and `data-align="center"` for parity measurements.

```mermaid
stateDiagram-v2
    [*] --> Loading
    Loading --> Loaded : currentUser loaded
    Loading --> Error : no token or request failed
    Loaded --> Navigating : route != resolved
    Navigating --> Rendered : navigation settles
    Error --> WaitingAuth : user authenticates
    Loaded --> WaitingAuth : user signs out
    WaitingAuth --> Loaded
```

**Diagram sources**
- [settings.rs:69-200](file://rust/crates/front-app/src/settings.rs#L69-L200)
- [access_context.rs:331-338](file://rust/crates/front-core/src/access_context.rs#L331-L338)

## Known Gaps and Residual Work
`PORTING_STATUS.md` records that settings leaves are marked implemented for seven permission-gated routes with real profile, data-model, and theme behavior, while Members, Roles, API keys, and General retain explicit unavailable states. `UI_PARITY.md` documents the 2026-12-01 milestone where navigation moved to the reference `User` / `Workspace` / `Other` grouping and the Profile page gained its sectioned DOM. It also retains earlier reference captures and measurements for the settings lane even though subsequent port work changed the actual implementation structure.

Residual areas include:

| Area | Status |
|---|---|
| Exact authenticated visual and interaction parity for settings leaves | Not conclusively verified. |
| Full E2E metadata cache refresh for settings pages | Open in broader UI parity tracking. |
| Members, Roles, API Keys, General backend-backed editors | Marked unavailable until backend modules land. |
| Community and Roles UI panels | Community is ported; Roles is registered but unrendered. |
| Live-captured leaf content gaps under `rust/parity/settings/` | Explicitly referenced in parity notes as requiring re-run and artifact population. |
| Full UI/behavior/performance parity | In progress. |
| Placeholder status of unported leaves | Must remain documented to avoid confusing modeled routes with functional editors. |
| Experience leaf reference rhythm | Port counted as closed at 49/49 nodes; remaining differences are shell offsets, missing localized calendar-start-day text, Monday/Sunday mismatch, heading/label positioning, border-radius and color shifts, spacing adjustments, and coordinate mismatches for visually hidden radio inputs. |
| RecordOpenRow interaction and visual polish | Local choice priority and invisible-click overlay are implemented; one residual delta notes a small top position shift for the Navigation section relative to the 2.61.0 reference. |
| Appearance tile radius | Updated from the deprecated `var(--t-border-radius-lg)` to `var(--t-border-radius-md)`, including per-corner `.appearance-segment` rules and transitioned `.appearance-content` with reduced-motion handling. |
| Profile Devices section wire depth | Session rows are present with label, description, status pills, and relative-time ladder, but the implementation focuses on display and does not connect to backend revoke/logout endpoints. |
| Calendar start day formatting accuracy | Wire contract and system fallback are implemented, but reference parity deltas still record missing localized calendar-start-day text and a Monday/Sunday mismatch. |
| `SettingsEmptyPlaceholder` integration | Wrapper is in place and exercised by `DataModelSettings` for the "No active objects" state; future empty leaves should reuse it rather than defining ad-hoc DOM containers. |

These gaps require clear wording: a settings route being present means the domain definition exists, not that the backend integration or full UI is complete.

**Section sources**
- [UI_PARITY.md:145-156](file://rust/UI_PARITY.md#L145-L156)
- [UI_PARITY.md:1020-1065](file://rust/UI_PARITY.md#L1020-L1065)
- [leaf-diff.md:1-57](file://rust/parity/settings/leaf/leaf-diff.md#L1-L57)

## Conclusion
The Settings pages combine a centralized settings model, grouped sidebar navigation, strict route-based access rules, and focused panels. The User group provides immediate value through Profile and Experience, while the Workspace group establishes the scaffold for data model management and future admin-oriented configuration. Community serves as the auxiliary, permission-free destination.

In the current repository state:

- Twelve settings routes are represented, with Profile, Experience, Data Model, Community, and Developers providing meaningful reference-aligned content.
- Member, role, API key, application, developer workflow table, communication, AI, layout, and general settings are modeled and permission-gated; many remain placeholders or unimplemented shells.
- Theme preference persists locally and synchronizes across components.
- The Data Model panel demonstrates safe async loading, metadata-revision reactivity, generated navigation, and a consistent empty-state wrapper.
- Community provides safe external links; Developers provides a tab bar and static shell.
- The Other group provides a safe external documentation link and the visible logout control.
- The Experience leaf is composed of Appearance choices, an Interface row with Language and Scale, a Navigation card with Side panel vs Full page, and a Formats section showing TimeZone, Date, Time, Number, and Calendar start day through the richer current-user query and system detection helpers.
- Appearance tiles now use `var(--t-border-radius-md)`, include per-corner `.appearance-segment` radius rules, and animate `.appearance-content` with reduced-motion support.
- Record-open rows are independent positioned blocks with isolation; clicks are served by an invisible `.record-open-action` overlay rather than nested label content, inputs carry explicit ids, and the local `choice` signal prioritizes immediate selection over the persisted `openRecordIn` value.
- The Profile section includes a Devices subsection that issues a `currentUserSessions` selection on the Metadata endpoint, parses session metadata into label/status/location/time descriptions, and renders an optimistic shell while awaiting responses.
- Calendar start day supports both the numeric values `0`, `1`, and `6` and enum strings such as `MONDAY`, `SUNDAY`, and `SATURDAY`; unknown values like `7` or `null` are treated as the SYSTEM case and render the Intl weekInfo-based reference copy.
- The Experience leaf port is recorded as closed at 49/49 nodes, with residual deltas limited to shell offsets, localized calendar-start-day text, visual rhythm details, and positions of visually hidden radio inputs.
- Capture and diff harnesses under `rust/tools/` target the expected `rust/parity/settings/leaf/` artifacts for measuring and comparing leaf-level reference rhythm.
- `SettingsEmptyPlaceholder` provides a shared `<div class="settings-empty-placeholder" data-align="...">` wrapper used by `DataModelSettings` to express the "No active objects are available." empty state; parity captures read the container class and `data-align` marker when comparing per-leaf visuals against the Twenty reference fixtures under `rust/parity/settings/leaf/`.

Extending Settings means updating the shared `SettingsSection` model, choosing a group and icon, defining permissions, wiring a renderer, selecting between available, empty, or unavailable presentation, and exercising leaf captures. Until backend-backed panels land, documentation should continue marking modeled routes and rendered functionality separately, and empty states should converge on the shared `SettingsEmptyPlaceholder` wrapper so parity comparisons have a stable anchor point.