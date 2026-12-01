# Settings Pages

<cite>
**Referenced Files in This Document**   
- [settings.rs](file://rust/crates/front-app/src/settings.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [client_config.rs](file://rust/crates/front-core/src/client_config.rs)
- [empty-states.css](file://rust/crates/front-app/assets/empty-states.css)
- [index.html](file://rust/crates/front-app/index.html)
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
This document describes the Settings pages in the Nudge frontend application. The Settings interface is the centralized place where users explore and configure their workspace experience. It distinguishes:

- **User-specific settings:** Experience preferences such as theme selection and a profile view for the current user.
- **Workspace-level configuration panels:** Profile information, object definitions, team members, roles, API keys, and general workspace options. In the current implementation these are gated by permissions and rendered as either live or placeholder content.
- **Admin-oriented controls:** Some administrative capabilities such as billing, tenant administration, and system monitoring are represented through broader permission flags and client configuration fields, though not all are surfaced directly by the Settings UI at present.

The Settings feature follows a permission-driven, route-based design with optimistic state updates and persistence of user preferences through browser local storage. Shipped but unsupported sections share a consistent `SettingsEmptyPlaceholder` presentation for empty and unavailable states.

## Project Structure
Settings is primarily implemented in the Rust/WebAssembly Leptos frontend (`front-app`) with shared permission and client configuration logic in `front-core`.

```mermaid
graph TB
    App["App bootstrap<br/>context providers"] --> Layout["WorkspaceLayout<br/>workspace navigation"]
    Layout --> SettingsPage["SettingsPage<br/>settings entry point"]
    SettingsPage --> AccessContext["Permission flag resolution"]
    SettingsPage --> ClientConfig["ClientConfig feature flags"]
    SettingsPage --> ProfileSection["Profile section"]
    SettingsPage --> ExperienceSection["Experience / Theme section"]
    SettingsPage --> DataModelSection["Data model objects list"]
    SettingsPage --> EmptyPlaceholders["Unavailable settings and object-empty state"]
    App --> AuthState["AuthState<br/>token, workspace ID, user"]
    Layout --> ThemeToggle["ThemeToggle<br/>global theme button"]
    DataModelSection --> EmptyStyles["empty-states.css<br/>.settings-empty-placeholder"]
```

**Diagram sources**
- [app.rs:35-46](file://rust/crates/front-app/src/app.rs#L35-L46)
- [app.rs:109-142](file://rust/crates/front-app/src/app.rs#L109-L142)
- [layout.rs:149-200](file://rust/crates/front-app/src/layout.rs#L149-L200)
- [settings.rs:62-200](file://rust/crates/front-app/src/settings.rs#L62-L200)
- [settings.rs:320-387](file://rust/crates/front-app/src/settings.rs#L320-L387)
- [access_context.rs:52-168](file://rust/crates/front-core/src/access_context.rs#L52-L168)
- [client_config.rs:6-105](file://rust/crates/front-core/src/client_config.rs#L6-L105)
- [empty-states.css:58-69](file://rust/crates/front-app/assets/empty-states.css#L58-L69)

**Section sources**
- [app.rs:35-172](file://rust/crates/front-app/src/app.rs#L35-L172)
- [layout.rs:114-200](file://rust/crates/front-app/src/layout.rs#L114-L200)
- [settings.rs:1-60](file://rust/crates/front-app/src/settings.rs#L1-L60)
- [index.html:77-85](file://rust/crates/front-app/index.html#L77-L85)

## Core Components
The Settings subsystem consists of several focused components and supporting contexts:

| Component | Responsibility | Key Behavior |
|---|---|---|
| `SettingsPage` | Routes and renders settings sections | Loads the current user, computes visible permissions, resolves requested vs allowed route, and displays either a live section or a loading/unavailable message. |
| `ProfileSettings` | Displays the current user's workspace profile data | Shows user ID, email, name, and verification status fetched from the current user GraphQL context. |
| `ExperienceSettings` | Lets the user choose theme preference | Updates the global theme signal and persists light/dark mode under the `nudge.theme` storage key. |
| `DataModelSettings` | Lists active workspace objects | Refreshes when the metadata cache revision changes and filters active records from the workspace metadata store. |
| `SettingsEmptyPlaceholder` | Generic container for empty shipped sections | Renders its children inside a `settings-empty-placeholder` element and accepts an optional `data-align` attribute. Used by the data-model empty state and suitable for future shipped-but-empty panels. |
| `UnavailableSettings` | Placeholder for unsupported sections | Renders a generic “Not available in this build.” message for future or currently gated panels. |
| `WorkspaceAccess` context | Holds workspace permissions and client configuration | Provides permission flags and feature flags to settings gating. |
| `AuthState` context | Holds authentication token, workspace ID, and current user | Supplies tokens for requests and stores persistent session values. |
| `ThemeToggle` | Global header control for appearance | Toggles light/dark theme and synchronizes both the global signal and local storage. |
| `WorkspaceLayout` | Workspace shell and sidebar navigation | Includes the Settings link in the drawer and applies auth/workspace loading behavior. |

**Section sources**
- [settings.rs:62-200](file://rust/crates/front-app/src/settings.rs#L62-L200)
- [settings.rs:201-323](file://rust/crates/front-app/src/settings.rs#L201-L323)
- [settings.rs:324-387](file://rust/crates/front-app/src/settings.rs#L324-L387)
- [auth.rs:18-35](file://rust/crates/front-app/src/auth.rs#L18-L35)
- [layout.rs:149-200](file://rust/crates/front-app/src/layout.rs#L149-L200)
- [app.rs:35-46](file://rust/crates/front-app/src/app.rs#L35-L46)

## Architecture Overview
The Settings UI is built as a reactive Leptos component tree:

1. `App` provides global contexts including `AuthState`, the theme signal, workspace metadata cache, and `WorkspaceAccess`.
2. `WorkspaceLayout` loads the current user, applies permissions, loads workspace metadata, and presents the main layout with the Settings entry in the left drawer.
3. `SettingsPage` reads route parameters, loads the authenticated user, evaluates visibility for each setting section, redirects if necessary, and renders the resolved panel.
4. Panels read from shared contexts for user state, permission flags, feature flags, and workspace metadata rather than managing all cross-cutting concerns locally.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Router as "Leptos Router"
    participant Layout as "WorkspaceLayout"
    participant Page as "SettingsPage"
    participant Service as "GraphQL Metadata Endpoint"
    participant Storage as "Browser LocalStorage"

    User->>Router: Navigate to "/settings/experience"
    Router->>Layout: Render workspace layout
    Layout->>Service: Fetch current user and metadata
    Layout-->>Layout: Apply PermissionContext and workspace config
    Router->>Page: Render Settings component
    Page->>Service: Load currentUser with permissionFlags
    Service-->>Page: Return current user and flags
    Page->>Page: Resolve allowed section
    Page->>Storage: Read/write "nudge.theme"
    Page-->>User: Render selected settings section
```

**Diagram sources**
- [layout.rs:89-200](file://rust/crates/front-app/src/layout.rs#L89-L200)
- [settings.rs:45-200](file://rust/crates/front-app/src/settings.rs#L45-L200)
- [auth.rs:57-117](file://rust/crates/front-app/src/auth.rs#L57-L117)

## Detailed Component Analysis

### Settings Route Resolution and Navigation
`SettingsPage` is the central controller for the settings area:

- It extracts the rest path from the route and tries to parse it into a `SettingsSection`.
- It asynchronously loads the current user using the stored authentication token.
- It compares the requested section with the first allowed section based on `PermissionContext` and `ClientConfig`.
- If needed, it navigates to the normalized URL.
- It renders an error notice when access cannot be loaded, a loading state while resolving, or the actual section component.

Current mapping between sections and routes:

| Settings Section | Route | Required Permission Flag | Runtime Rendering |
|---|---|---:|---|
| Profile | `/settings/profile` | `PROFILE_INFORMATION` | Reads current user fields and shows account details. |
| Experience | `/settings/experience` | None (always allowed) | Theme selector; writes persisted preference. |
| Data Model | `/settings/objects` | `DATA_MODEL` | Lists active objects using workspace metadata. Uses `SettingsEmptyPlaceholder` when no active objects exist. |
| Members | `/settings/members` | `WORKSPACE_MEMBERS` | Unavailable placeholder. |
| Roles | `/settings/roles` | `ROLES` | Unavailable placeholder. |
| API Keys | `/settings/api-keys` | `API_KEYS_AND_WEBHOOKS` | Unavailable placeholder. |
| General | `/settings/general` | `WORKSPACE` | Unavailable placeholder. |

```mermaid
flowchart TD
    Start(["Route changed"]) --> Parse["Parse rest path into SettingsSection"]
    Parse --> HasSection{"Valid section?"}
    HasSection -->|No| Fallback["Resolve to first allowed section"]
    HasSection -->|Yes| CheckAllowed["Check permission flags and feature flags"]
    CheckAllowed --> Allowed{"Allowed?"}
    Allowed -->|No| Redirect["Redirect to allowed section"]
    Allowed -->|Yes| Continue["Continue rendering requested section"]
    Fallback --> Redirect
    Redirect --> Render["Render current section"]
    Continue --> Render
    Render --> End(["Done"])
```

**Diagram sources**
- [settings.rs:16-60](file://rust/crates/front-app/src/settings.rs#L16-L60)
- [settings.rs:62-200](file://rust/crates/front-app/src/settings.rs#L62-L200)
- [access_context.rs:52-168](file://rust/crates/front-core/src/access_context.rs#L52-L168)

**Section sources**
- [settings.rs:16-200](file://rust/crates/front-app/src/settings.rs#L16-L200)
- [access_context.rs:52-168](file://rust/crates/front-core/src/access_context.rs#L52-L168)

### User Permissions and Feature Gating
Permission gating for settings sections is defined centrally:

- `PermissionFlag` enumerates feature-scoped permissions such as `ProfileInformation`, `DataModel`, `WorkspaceMembers`, `Roles`, `ApiKeysAndWebhooks`, `Workspace`, `Billing`, and more.
- `PermissionContext` holds the set of flags provided in `currentUser.currentUserWorkspace.permissionFlags`.
- `SettingsSection.access_rule()` maps each settings leaf to one required permission flag.
- `SettingsAccessRule.allows()` also checks `ClientConfig.feature_enabled()` so that feature-flagged back-end gates can apply even if the user has the base permission flag.

For the current build:

- Only `Experience` has no permission requirement.
- Every other section maps to exactly one permission flag.
- Feature flags do not currently gate any settings section because `required_feature` is `None` for the listed sections, but the mechanism exists for adding features later.

```mermaid
classDiagram
    class PermissionFlag {
        <<enum>>
        +ApiKeysAndWebhooks
        +Workspace
        +WorkspaceMembers
        +Roles
        +DataModel
        +Security
        +Workflows
        +Impersonate
        +SsoBypass
        +Applications
        +MarketplaceApps
        +Layouts
        +Billing
        +AiSettings
        +Ai
        +Views
        +UploadFile
        +DownloadFile
        +SendEmailTool
        +CreateCalendarEventTool
        +HttpRequestTool
        +CodeInterpreterTool
        +ImportCsv
        +ExportCsv
        +ConnectedAccounts
        +ProfileInformation
        +ReadPrivateChannels
    }

    class PermissionContext {
        -flags
        +from_permission_flags(flags)
        +flag_map()
        +from_current_user(user)
        +allows(flag) bool
    }

    class SettingsSection {
        <<enum>>
        +ALL
        +as_str() str
        +label() str
        +route() str
        +access_rule() Option
    }

    class SettingsAccessRule {
        +permission
        +required_feature
        +allows(permissions, config) bool
    }

    PermissionContext --> PermissionFlag : "contains"
    SettingsSection --> PermissionFlag : "maps to"
    SettingsAccessRule --> PermissionContext : "evaluates"
    SettingsAccessRule --> PermissionFlag : "uses"
```

**Diagram sources**
- [access_context.rs:12-50](file://rust/crates/front-core/src/access_context.rs#L12-L50)
- [access_context.rs:52-168](file://rust/crates/front-core/src/access_context.rs#L52-L168)
- [settings.rs:252-319](file://rust/crates/front-app/src/settings.rs#L252-L319)

**Section sources**
- [access_context.rs:12-168](file://rust/crates/front-core/src/access_context.rs#L12-L168)
- [settings.rs:252-319](file://rust/crates/front-app/src/settings.rs#L252-L319)

### User-Specific Settings

#### Profile Panel
The Profile panel displays read-only information derived from the current user:

- Fields include user ID, email, first name, last name, and whether the email is verified.
- Missing or empty string values render as helpful fallback text rather than blank fields.
- It does not provide editing controls in the current implementation.

Data comes from the GraphQL query used by `load_current_user`, which returns the shape expected by `PermissionContext::from_current_user`.

**Section sources**
- [settings.rs:201-234](file://rust/crates/front-app/src/settings.rs#L201-L234)
- [settings.rs:21-44](file://rust/crates/front-app/src/settings.rs#L21-L44)

#### Experience and Appearance Customization
The Experience panel manages appearance customization, specifically the theme:

- A select control offers Light and Dark modes.
- Changing the value updates the global `Scheme` signal.
- The new theme is written to `localStorage` under the constant key `nudge.theme`.
- The `App` component initializes its theme from `read_storage("nudge.theme")`, falling back to the system preference before choosing a default.
- The global theme is applied by updating the root document element class and `color-scheme` style attribute.

```mermaid
flowchart TD
    Change["User selects theme option"] --> Compute["Compute next Scheme"]
    Compute --> Signal["Update global theme RwSignal"]
    Signal --> Storage["Write nudge.theme to localStorage"]
    Signal --> Style["Apply document root class and color-scheme"]
    Style --> Render["Reactively re-render UI with new theme"]
```

**Diagram sources**
- [settings.rs:236-269](file://rust/crates/front-app/src/settings.rs#L236-L269)
- [auth.rs:18-35](file://rust/crates/front-app/src/auth.rs#L18-L35)
- [app.rs:109-142](file://rust/crates/front-app/src/app.rs#L109-L142)

**Section sources**
- [settings.rs:236-269](file://rust/crates/front-app/src/settings.rs#L236-L269)
- [auth.rs:18-35](file://rust/crates/front-app/src/auth.rs#L18-L35)
- [app.rs:109-142](file://rust/crates/front-app/src/app.rs#L109-L142)

### Workspace-Level Configuration Panels

#### Object Definitions
The Data Model panel lists the active objects in the workspace. Its responsibilities are:

- Reading the current authentication token.
- Subscribing to the workspace metadata cache revision.
- Loading metadata through `WorkspaceMetadata.load(token)`.
- Filtering only active objects.
- Rendering links to each object’s pluralized route.

When there are no active objects, the panel renders `SettingsEmptyPlaceholder` with the message “No active objects are available.” rather than showing an empty list. This is the shipped settings domain currently wired to the empty-state presentation.

Validation-rule routing for individual objects is handled within the same panel: when the rest path matches `/settings/validation-rules`, it opens the object validation rules route guarded by object editability and the `DATA_MODEL` permission.

This panel demonstrates the common pattern for workspace configuration panels: fetch data based on the metadata schema rather than hardcoding business entities.

**Section sources**
- [settings.rs:271-323](file://rust/crates/front-app/src/settings.rs#L271-L323)
- [settings.rs:320-387](file://rust/crates/front-app/src/settings.rs#L320-L387)
- [layout.rs:89-146](file://rust/crates/front-app/src/layout.rs#L89-L146)

#### Team Management, Object Permissions, Integrations, and Admin Controls
In the current source:

- Team management panels for members and roles are registered as settings sections but rendered by `UnavailableSettings`.
- Object permissions are controlled through backend permission flags rather than a dedicated front-end form.
- Integrations are represented through client configuration fields such as calendar and messaging provider toggles, but there is no explicit settings UI component wired for them yet.
- Billing integration is represented by the `Billing` permission flag and by `ClientConfig.billing`, again without a visible settings panel in this snapshot.
- System monitoring is not exposed through the current Settings UI.

These represent clear extension points for adding admin-only controls, server-administered integrations, and billing dashboards once additional permission rules and feature flags are introduced. Future shipped but unsupported sections can adopt `SettingsEmptyPlaceholder` alongside `UnavailableSettings` to keep the empty-state visual language consistent across shipped domains.

**Section sources**
- [settings.rs:152-196](file://rust/crates/front-app/src/settings.rs#L152-L196)
- [settings.rs:389-457](file://rust/crates/front-app/src/settings.rs#L389-L457)
- [access_context.rs:12-50](file://rust/crates/front-core/src/access_context.rs#L12-L50)
- [client_config.rs:6-105](file://rust/crates/front-core/src/client_config.rs#L6-L105)

### Empty-State Presentation for Shipped Settings Domains
Shipped but currently empty or unsupported sections use a consistent empty-state approach:

- Unsupported settings panels use `UnavailableSettings`, which renders the section label and “Not available in this build.”
- The shipped Data Model domain uses `SettingsEmptyPlaceholder` when no active objects are returned by the workspace metadata.
- `SettingsEmptyPlaceholder` renders a wrapper `div` with class `settings-empty-placeholder` and an optional `data-align` attribute whose value defaults to `"center"`.
- Its styling lives in `assets/empty-states.css` under `.settings-empty-placeholder`, covering normal alignment and `[data-align="left"]`.
- The stylesheet is included into the front-end bundle via Trunk in `rust/crates/front-app/index.html`.

This separation matters: `UnavailableSettings` documents a missing implementation, while `SettingsEmptyPlaceholder` represents a valid data state that should look familiar even when the feature content is still empty.

```mermaid
flowchart TD
    ShippedDomain["Shipped settings domain"] --> DataState{"Data present?"}
    DataState -->|Yes| Content["Live feature content"]
    DataState -->|No| Empty["SettingsEmptyPlaceholder"]
    Unsupported["Unsupported settings domain"] --> NotAvailable["UnavailableSettings"]
    Empty --> CSS[".settings-empty-placeholder styles"]
    NotAvailable --> Text["'Not available in this build.'"]
```

**Diagram sources**
- [settings.rs:320-387](file://rust/crates/front-app/src/settings.rs#L320-L387)
- [settings.rs:389-457](file://rust/crates/front-app/src/settings.rs#L389-L457)
- [empty-states.css:58-69](file://rust/crates/front-app/assets/empty-states.css#L58-L69)
- [index.html:77-85](file://rust/crates/front-app/index.html#L77-L85)

**Section sources**
- [settings.rs:320-457](file://rust/crates/front-app/src/settings.rs#L320-L457)
- [empty-states.css:58-69](file://rust/crates/front-app/assets/empty-states.css#L58-L69)
- [index.html:77-85](file://rust/crates/front-app/index.html#L77-L85)

## Dependency Analysis
The Settings subsystem depends on routing, authentication, workspace metadata, permissions, and client configuration.

```mermaid
graph LR
    App["app.rs"] --> Layout["layout.rs"]
    App --> Settings["settings.rs"]
    Layout --> App
    Settings --> App
    Settings --> Access["access_context.rs"]
    Settings --> Config["client_config.rs"]
    Layout --> Access
    App --> Config
```

**Diagram sources**
- [app.rs:35-172](file://rust/crates/front-app/src/app.rs#L35-L172)
- [layout.rs:1-40](file://rust/crates/front-app/src/layout.rs#L1-L40)
- [settings.rs:1-20](file://rust/crates/front-app/src/settings.rs#L1-L20)
- [access_context.rs:52-168](file://rust/crates/front-core/src/access_context.rs#L52-L168)
- [client_config.rs:6-105](file://rust/crates/front-core/src/client_config.rs#L6-L105)

Key dependencies:

- `SettingsPage` depends on `PermissionContext`, `SettingsSection`, `SettingsAccessRule`, and `ClientConfig`.
- `WorkspaceLayout` subscribes to metadata revisions and propagates the current user’s permission context through the `WorkspaceAccess` context.
- `AuthState` drives authentication decisions and persists token and workspace identifiers.
- Theme preference is shared across `App`, `WorkspaceLayout`, `ThemeToggle`, and `ExperienceSettings`.
- The Data Model panel also depends on `WorkspaceMetadata` to load active object definitions.
- `SettingsEmptyPlaceholder` depends on the `empty-states.css` stylesheet included in `index.html`.

**Section sources**
- [app.rs:35-172](file://rust/crates/front-app/src/app.rs#L35-L172)
- [layout.rs:89-200](file://rust/crates/front-app/src/layout.rs#L89-L200)
- [settings.rs:1-60](file://rust/crates/front-app/src/settings.rs#L1-L60)
- [index.html:77-85](file://rust/crates/front-app/index.html#L77-L85)

## Performance Considerations

- **Lazy loading per section:** Settings loads the current user and permission flags asynchronously; until then, it reports a loading state rather than blocking synchronous rendering.
- **Metadata revision awareness:** Both workspace layout and data-model-related settings react to `metadata_cache.revision`, avoiding unnecessary reloads unless the workspace metadata has changed.
- **Generation counters:** Effects use generation signals to ignore stale asynchronous results after reruns, preventing race conditions between concurrent navigation or context updates.
- **Minimal DOM writes:** Theme changes update one global signal and persist to local storage instead of reading/writing unrelated settings repeatedly.
- **Placeholder sections:** Unsupported workspace configuration panels avoid expensive backend calls by rendering lightweight placeholders.
- **Empty-state consistency:** Using `SettingsEmptyPlaceholder` for valid but empty data avoids separate heavy layout calculations; the component is a simple wrapper styled by the shared CSS file.

Recommendations when expanding settings:

- Keep expensive network work inside async tasks and guarded by generation checks.
- Prefer subscription patterns against shared caches such as workspace metadata where appropriate.
- Avoid storing large payloads in local storage; prefer lightweight strings like theme or server URL.
- Separate UI rendering from validation and mutation logic to keep reactive views predictable.
- Use `SettingsEmptyPlaceholder` for valid empty-data states and `UnavailableSettings` for not-yet-implemented domains, keeping presentation choices intentional.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Issues

| Symptom | Likely Cause | Diagnostic Action |
|---|---|---|
| Settings page shows “Authentication required.” | No authentication token was available when the effect ran. | Verify the user is signed in and that `AuthState.token` is set. |
| Settings redirect away from the requested route immediately | Requested section is not allowed by `PermissionContext` or `ClientConfig`. | Inspect `currentUser.currentUserWorkspace.permissionFlags` and confirm the required `PermissionFlag` is present. |
| Experience settings appear but theme does not persist | `localStorage` is unavailable or storage write fails silently. | Check browser console errors around local storage access and verify the `nudge.theme` key. |
| Data model shows loading forever | Workspace metadata fetch failed or never completed. | Inspect metadata cache loading logic and network responses for the workspace metadata endpoint. |
| Data model shows an empty-message banner | No active objects are returned, so the panel renders `SettingsEmptyPlaceholder`. | Check whether workspace metadata contains active records; this is not necessarily an error. |
| Workspace member or role settings always show “not available” | Those sections are implemented as placeholders in the current build. | Confirm that `Members`, `Roles`, `ApiKeys`, or `General` map to `UnavailableSettings`. |
| Settings section should be accessible but is missing | Missing permission flag or required feature flag. | Add the corresponding flag to `PermissionContext` and ensure feature-gated sections use `required_feature` correctly. |
| Empty state looks broken or unstyled | `empty-states.css` is missing from the bundle or contains a different selector. | Verify `index.html` includes `assets/empty-states.css` and that `.settings-empty-placeholder` selectors are present. |

### Validating New Sections
When adding a new settings section:

1. Add the section variant to `SettingsSection`.
2. Define stable route text and label.
3. Map the section to a `PermissionFlag` through `access_rule()`.
4. Implement a rendering branch inside `SettingsPage`.
5. Decide whether the section should use `UnavailableSettings` for not-ready implementations or `SettingsEmptyPlaceholder` for valid empty data.
6. Include `empty-states.css` if relying on `.settings-empty-placeholder` and add tests asserting parsing, permission gating, fallback behavior, and empty-state rendering.

### Form Validation Pattern
The current Settings UI does not expose mutable forms for workspace configuration. Existing validation patterns in the repository are useful templates:

- For display-only values, normalize missing data to readable fallback strings as seen in the profile section.
- For future forms, separate user input state from submitted payloads and validate inputs before mutation.
- Surface validation feedback through the same alert/reporting patterns already used for errors in Settings and record editing flows.
- Keep empty-state messaging distinct from validation errors; the data-model empty banner communicates “no active objects,” while `record-error` alerts report failure states.

**Section sources**
- [settings.rs:62-200](file://rust/crates/front-app/src/settings.rs#L62-L200)
- [settings.rs:236-269](file://rust/crates/front-app/src/settings.rs#L236-L269)
- [settings.rs:320-457](file://rust/crates/front-app/src/settings.rs#L320-L457)
- [empty-states.css:58-69](file://rust/crates/front-app/assets/empty-states.css#L58-L69)
- [index.html:77-85](file://rust/crates/front-app/index.html#L77-L85)

## Conclusion
The Settings pages in Nudge combine a permission-driven route resolver with small, focused panels. At present:

- The **Experience** panel is fully functional and synchronizes theme preference across signals and local storage.
- The **Profile** panel displays current-user data without editing.
- The **Data Model** panel demonstrates how workspace object configuration is surfaced, including an empty-data state rendered through `SettingsEmptyPlaceholder`.
- **Team management**, **object permissions**, **integrations**, **billing**, and **system monitoring** have representation through shared permission flags and client configuration, but most are placeholders in the UI.
- Added support for `SettingsEmptyPlaceholder` makes empty-data messages in shipped settings domains visually consistent with planned and existing empty states, while `UnavailableSettings` continues to communicate not-available builds.
- Adding new categories requires extending `SettingsSection`, defining access rules, wiring a renderer, choosing the correct empty or unavailable presentation, and validating the route normalization logic.

This structure keeps Settings extensible, permission-aware, and consistent with the broader Nudge architecture.