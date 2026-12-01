# Tauri Desktop Integration

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [Cargo.toml](file://rust/Cargo.toml)
- [DECISIONS.md](file://rust/DECISIONS.md)
- [MAP.md](file://rust/MAP.md)
- [frontend-architecture.md](file://rust/research/frontend-architecture.md)
- [build-frontend.sh](file://rust/tools/build-frontend.sh)
- [front-app Cargo.toml](file://rust/crates/front-app/Cargo.toml)
- [Trunk.toml](file://rust/crates/front-app/Trunk.toml)
- [index.html](file://rust/crates/front-app/index.html)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [drawer-tabs.css](file://rust/crates/front-app/assets/drawer-tabs.css)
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
This document describes how Nudge bundles its Leptos frontend for cross-platform desktop deployment through Tauri. At present, the repository ships a fully configured Trunk-based static asset pipeline inside `crates/front-app`, while the Tauri 2 desktop shell is planned but not yet installed according to the project map. The intended design uses Tauri as a thin client shell whose browser window hosts the Leptos CSR application built by Trunk; the UI then communicates with the Rust axum server over ordinary HTTP APIs rather than through embedded backend logic.

The frontend's navigation shell includes a workspace-level tab switcher above the drawer items. It lets users toggle between a **Home** view driven by normal workspace routes and a **Settings** view driven by `/settings` paths, with a collapsed compact mode on screens up to 768 pixels wide and full labels for active tabs.

## Project Structure
The relevant code for the desktop bundle split across three areas:

- `crates/front-app` — the Leptos CSR app, build configuration, page entrypoint, navigation shell, and styles.
- `tools/build-frontend.sh` — the shell entry point that invokes Trunk in release mode.
- Workspace metadata — the root `Cargo.toml` intentionally excludes the Tauri crate at this stage until toolchains are installed.

```mermaid
graph TB
  A["Workspace root<br/>rust/Cargo.toml"] --> B["Frontend crate<br/>crates/front-app"]
  B --> C["Trunk configuration<br/>Trunk.toml"]
  B --> D["Entry page<br/>index.html"]
  B --> E["Navigation shell<br/>src/layout.rs"]
  B --> F["Drawer tab styles<br/>assets/drawer-tabs.css"]
  A --> G["Build helper<br/>tools/build-frontend.sh"]
  G --> H["trunk build --release"]
```

**Diagram sources**
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [front-app Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [index.html:84-85](file://rust/crates/front-app/index.html#L84-L85)
- [layout.rs:130-145](file://rust/crates/front-app/src/layout.rs#L130-L145)
- [drawer-tabs.css:1-122](file://rust/crates/front-app/assets/drawer-tabs.css#L1-L122)

**Section sources**
- [README.md:1-100](file://README.md#L1-L100)
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [MAP.md:16-19](file://rust/MAP.md#L16-L19)

## Core Components
The current Tauri integration path consists of two operational pieces:

| Area | Responsibility | Status |
|---|---|---|
| Frontend crate | Pure Leptos CSR app targeting `wasm32-unknown-unknown` | Implemented |
| Trunk pipeline | Compiles Rust frontend modules into WASM and emits optimized static assets | Implemented |
| Build script | Runs Trunk in release mode and prepares fonts and an icon | Implemented |
| Tauri desktop shell | Native host process serving bundled assets or proxying to the server | Planned but not installed |

The frontend crate declares itself as the binary named `nudge-front-app`. Its dependencies include Leptos with the CSR feature, routing, metadata support, shared front-end core and UI crates, and standard Wasm interop helpers. It does not currently depend on Tauri.

Its workspace navigation shell renders a `drawer-tab-switcher` group containing Home and Settings buttons above the object and automation links inside `navigation-drawer`. The route-based selection treats any path beginning with `/settings` as Settings and everything else as Home.

**Section sources**
- [front-app Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [README.md:86-94](file://README.md#L86-L94)
- [layout.rs:130-145](file://rust/crates/front-app/src/layout.rs#L130-L145)
- [layout.rs:308-334](file://rust/crates/front-app/src/layout.rs#L308-L334)

## Architecture Overview
Nudge follows a thin-client architecture for the desktop experience:

```mermaid
sequenceDiagram
    participant User as "End user"
    participant Tauri as "Tauri 2 shell (planned)"
    participant WebView as "Browser engine webview"
    participant Assets as "Bundled HTML/CSS/WASM assets"
    participant App as "Leptos CSR app"
    participant Server as "Axum HTTP/GraphQL server"

    User->>Tauri: Launch desktop app
    Tauri->>Assets: Load packaged frontend
    Assets->>WebView: Serve index.html and static files
    WebView->>App: Run compiled Leptos WASM
    App->>Server: HTTP / REST / GraphQL requests
    Server-->>App: API responses
    App-->>WebView: Rendered UI
```

Key properties documented by the project:

- The Leptos UI is pure client-side rendered WASM served by Trunk.
- Tauri hosts the shell and displays the frontend without embedding the backend.
- The desktop UI talks to the server through the same URL-driven API used by any browser client.
- Development currently requires Postgres and Redis running separately.

```mermaid
graph TB
  subgraph "Desktop runtime"
    Tauri["Tauri 2 shell"]
    WebView["Web view"]
    Assets["Static bundle<br/>HTML + CSS + WASM"]
  end

  subgraph "Runtime services"
    Server["Axum server"]
    Database["PostgreSQL"]
    Cache["Redis"]
  end

  Tauri --> WebView
  WebView --> Assets
  Assets --> WebView
  WebView --> Server
  Server --> Database
  Server --> Cache
```

**Diagram sources**
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)
- [README.md:100-144](file://README.md#L100-L144)

**Section sources**
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)
- [frontend-architecture.md:507-513](file://rust/research/frontend-architecture.md#L507-L513)

## Detailed Component Analysis

### Trunk Build Configuration
`Trunk.toml` defines the complete build profile used by the frontend crate:

- **Build target**: The build entry point is `index.html`.
- **Development server**: When running locally, Trunk binds to `127.0.0.1` on port `8080`.
- **Wasm-bindgen version**: Pinning ensures reproducible compilation of Leptos-generated WASM bindings against the JavaScript side.

This configuration keeps the Trunk pipeline separate from other Rust crates. The build helper explicitly changes into `crates/front-app` before invoking Trunk, avoiding ambiguity about which crate owns the frontend build.

```mermaid
flowchart TD
  Start(["trunk build --release"]) --> LoadConfig["Read Trunk.toml"]
  LoadConfig --> ResolveTarget["Resolve build target index.html"]
  ResolveTarget --> CompileWASM["Compile Leptos crate to wasm32"]
  CompileWASM --> Bindings["Generate wasm-bindgen JS glue"]
  Bindings --> CopyAssets["Copy icons, manifest, fonts, CSS"]
  CopyAssets --> EmitBundle["Emit optimized dist bundle"]
  EmitBundle --> End(["Production frontend artifacts"])
```

**Diagram sources**
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)

#### Entrypoint and Asset Pipeline
The page is a minimal single-page application:

- The root `<div id="root">` is the Leptos render target.
- Static resources such as icons, the web manifest, fonts, tokens, stylesheets, and animations are declared with Trunk directives.
- The page listens for a custom `TrunkApplicationStarted` event, then calls the exported `wasm_start()` function from the compiled Leptos bundle.
- Theme-aware base colors adapt between light and dark modes through CSS variables.

```mermaid
flowchart TD
  LoadHTML["Browser loads index.html"] --> AttachEventListener["Register TrunkApplicationStarted listener"]
  AttachEventListener --> InjectBindings["Trunk injects JS loader and wasm_start()"]
  InjectBindings --> FireEvent["Fire TrunkApplicationStarted"]
  FireEvent --> CallStart["Call wasm_start()"]
  CallStart --> HydrateUI["Hydrate Leptos CSR application"]
```

**Diagram sources**
- [index.html:82-89](file://rust/crates/front-app/index.html#L82-L89)

**Section sources**
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)
- [index.html:1-89](file://rust/crates/front-app/index.html#L1-L89)

### Workspace Layout and Drawer Tab Switcher
The drawer tab switcher sits at the top of the navigation drawer and exposes two mutually exclusive modes:

- **Home** — represents the normal workspace view. Clicking it navigates to `/objects/people`.
- **Settings** — represents the application settings area under `/settings/*`. Clicking it navigates to `/settings`.

The owning component is `WorkspaceLayout`, and the reusable tab button is `DrawerTab`:

| Item | Responsibility | Key behavior |
|---|---|---|
| `DrawerTab` | Renders one selectable tab with tooltip fallback when collapsed | Accepts `label`, `active`, `collapsed`, and `select`; applies `drawer-tab` plus `is-active`; renders children through a Tooltip outside collapsed state |
| `drawer_tab_matches_path` | Derives mode from the current URL | Paths starting with `/settings` return `"settings"`; otherwise `"home"` |
| `drawer_is_collapsed_signal` | Tracks whether the sidebar should show only icons | Uses `window.match_media("(max-width: 768px)")` and subscribes to resize `change` events |
| `is_home_tab` / `is_settings_tab` | Computed signals derived from `use_url().path()` | Prevent redundant navigation when switching to the already selected mode |
| Navigation drawer | Contains `drawer-tab-switcher`, object routes, Automations, and create actions | Renders tabs above drawer items in `navigation-drawer` |

Selection callbacks guard against unnecessary navigation:

- `select_home` navigates only when the current route is already the Settings mode.
- `select_settings` navigates only when the current route is not the Settings mode.
- Routes like `/getting-started`, `/workflows`, `/agents`, and per-object routes under `/objects/:namePlural` remain part of Home mode.

Active state comes from `active` props bound to computed memo signals. Both tabs receive `role="group"` through their container and use `aria-current="true"` to identify the active control.

At 768 pixels or less, the CSS collapses each tab into a 32×32 square and hides label text even on the active tab. Above that breakpoint, the active tab expands to show its label, while inactive tabs remain icon-only. A `prefers-reduced-motion` media query disables transitions for both the button and its animated label.

```mermaid
stateDiagram-v2
    [*] --> ActiveHome : Route != "/settings*"
    [*] --> ActiveSettings : Route starts with "/settings"
    ActiveHome --> ActiveSettings : Click Settings tab
    ActiveSettings --> ActiveHome : Click Home tab
    ActiveHome --> CollapsedHome : max-width 768px matches
    ActiveSettings --> CollapsedSettings : max-width 768px matches
    CollapsedHome --> ActiveHome : Width grows past 768px
    CollapsedSettings --> ActiveSettings : Width shrinks to ≤ 768px
```

**Diagram sources**
- [layout.rs:44-58](file://rust/crates/front-app/src/layout.rs#L44-L58)
- [layout.rs:60-118](file://rust/crates/front-app/src/layout.rs#L60-L118)
- [layout.rs:130-145](file://rust/crates/front-app/src/layout.rs#L130-L145)
- [layout.rs:147-188](file://rust/crates/front-app/src/layout.rs#L147-L188)
- [layout.rs:308-334](file://rust/crates/front-app/src/layout.rs#L308-L334)
- [drawer-tabs.css:91-122](file://rust/crates/front-app/assets/drawer-tabs.css#L91-L122)

#### Accessibility and Interaction Model
The drawer tab switcher relies on keyboard-accessible `<button>` elements rather than custom key handlers. Each tab reports:

- `role="group"` on the `drawer-tab-switcher` container.
- `aria-label` from the tab's label prop.
- `aria-current="true"` only while active.
- Focus outlines from `.drawer-tab:focus-visible`.
- Tooltips around icons in the collapsed state for screen readers and low-resolution devices.

There are no global hotkeys defined solely for switching between Home and Settings; the behavior is driven by clicking the drawer tabs and using normal `leptos_router::use_navigate` routing. If future work adds platform hotkeys, they should dispatch the same `select_home` and `select_settings` callbacks rather than mutating presentation state directly.

**Section sources**
- [layout.rs:44-58](file://rust/crates/front-app/src/layout.rs#L44-L58)
- [layout.rs:60-118](file://rust/crates/front-app/src/layout.rs#L60-L118)
- [layout.rs:147-188](file://rust/crates/front-app/src/layout.rs#L147-L188)
- [layout.rs:308-334](file://rust/crates/front-app/src/layout.rs#L308-L334)
- [drawer-tabs.css:9-122](file://rust/crates/front-app/assets/drawer-tabs.css#L9-L122)

### Platform-Specific Desktop Shell and Packaging
The repository documents the intended platform matrix and behavior:

- Supported targets: Windows, macOS, and Linux.
- The shell is a native desktop app wrapping the frontend.
- The shell is planned under `crates/desktop` and is part of Wave 5.

According to the current state:

- `cargo-tauri` is not installed.
- The root workspace deliberately excludes the Tauri crate until toolchain prerequisites are satisfied.
- The Tauri shell is not embedded with the backend.

Because the Tauri crate has not been introduced yet, there are no committed `tauri.conf.json` files, Tauri command definitions, or packaging scripts visible in this snapshot. Future work should follow the existing architectural decisions: configure the shell to display the server’s frontend URL, keep the backend external, and avoid embedding the Rust server process in the Tauri app.

**Section sources**
- [README.md:86-94](file://README.md#L86-L94)
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)
- [MAP.md:16-19](file://rust/MAP.md#L16-L19)
- [Cargo.toml:3-6](file://rust/Cargo.toml#L3-L6)
- [frontend-architecture.md:724-729](file://rust/research/frontend-architecture.md#L724-L729)

### IPC Channel Between Backend Commands and Frontend
The repository's current design deliberately avoids custom desktop-specific RPC channels:

- The UI is a normal HTTP client against the axum server.
- Tauri serves or proxies the generated frontend bundle.
- There is no evidence in the analyzed files of Tauri `@tauri-apps/api` bindings being used by `crates/front-app`, nor are there Rust Tauri `#[command]` handlers visible in the extracted source tree.

The expected interaction model is therefore HTTP-based IPC at the application boundary rather than direct Tauri IPC between Rust commands and JavaScript:

```mermaid
sequenceDiagram
    participant FE as "Leptos frontend"
    participant HTTP as "HTTP client"
    participant API as "Server API"
    participant DB as "PostgreSQL"

    FE->>HTTP: Normal fetch/XMLHttpRequest call
    HTTP->>API: HTTP request to configured server URL
    API->>DB: Query or mutation via database layer
    DB-->>API: Result
    API-->>HTTP: JSON response
    HTTP-->>FE: Parsed data
    FE-->>FE: Update component state
```

This approach matches the committed decision that the UI shares one contract with every other consumer of the server.

```mermaid
classDiagram
  class LeptosFrontend {
    +CSR WASM bundle
    +Routed product pages
    +Auth and record views
    +Drawer tab switcher
    +HTTP calls to server
  }

  class AxumServer {
    +REST endpoints
    +GraphQL endpoint
    +Authentication
    +Database mutations
  }

  class Postgres {
    +Schema-per-workspace isolation
    +Core and workspace tables
  }

  LeptosFrontend --> AxumServer : "HTTP / REST / GraphQL"
  AxumServer --> Postgres : "sqlx queries"
```

**Diagram sources**
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)
- [README.md:100-144](file://README.md#L100-L144)
- [layout.rs:147-188](file://rust/crates/front-app/src/layout.rs#L147-L188)

**Section sources**
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)
- [frontend-architecture.md:523-537](file://rust/research/frontend-architecture.md#L523-L537)

### File System Access Through Tauri Security Model
In a future Tauri desktop shell, filesystem access should be handled through Tauri's secure capability system rather than unrestricted JavaScript filesystem APIs. Recommended guidance based on the current architecture:

1. Expose only narrowly scoped Rust commands behind explicit capabilities.
2. Restrict file operations to user-writable locations where possible.
3. Validate file paths, types, sizes, and content before writing.
4. Surface errors back to the frontend as typed results.
5. Treat the desktop IPC channel as untrusted like any other HTTP client.

These guidelines are compatible with the repository's broader posture: the Tauri shell remains a thin client, and sensitive operations live on the server or in vetted Tauri commands.

**Section sources**
- [DECISIONS.md:11-17](file://rust/DECISIONS.md#L11-L17)
- [DECISIONS.md:43-47](file://rust/DECISIONS.md#L43-L47)

### Build and Packaging Workflow
The current documented workflow separates frontend and backend concerns:

```mermaid
flowchart TD
  DevStart["Install Rust toolchain"] --> PrepareBackend["Start Postgres and Redis"]
  PrepareBackend --> InstallTrunk["Install trunk and cargo-tauri"]
  InstallTrunk --> BuildFrontend["Run tools/build-frontend.sh"]
  BuildFrontend --> GenerateAssets["trunk build --release"]
  GenerateAssets --> BundleShell["Tauri builds native packages"]
  BundleShell --> Distribute["Distribute Windows / macOS / Linux apps"]
```

At this stage:

- The Rust toolchain and `wasm32-unknown-unknown` target are required.
- Docker Compose runs Postgres and Redis.
- Trunk must be installed before Wave 5 frontend development can proceed.
- `cargo-tauri` is listed as a missing prerequisite.

**Section sources**
- [README.md:68-94](file://README.md#L68-L94)
- [MAP.md:16-19](file://rust/MAP.md#L16-L19)
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)
- [frontend-architecture.md:523-537](file://rust/research/frontend-architecture.md#L523-L537)

### Verification and Parity Evidence
The drawer tab switcher has parity evidence under the UI parity artifacts, including comparison fixtures for objects plane snapshots captured after implementing the tab bar. The test module also asserts:

- Routes under `/objects` and `/getting-started` are treated as Home.
- `/settings` and paths prefixed by `/settings` are treated as Settings.
- Only active, non-system, non-remote objects appear in the workspace section, sorted by plural label.

These assertions provide a stable baseline for later visual tests against reference screenshots or recorded DOM trees.

**Section sources**
- [layout.rs:339-367](file://rust/crates/front-app/src/layout.rs#L339-L367)
- [UI_PARITY.md:1-50](file://rust/UI_PARITY.md#L1-L50)

## Dependency Analysis
The frontend dependency chain stays within Rust and Trunk until Tauri becomes part of the build graph:

```mermaid
graph LR
  Node["Operating system"] --> Cargo["Cargo / Rust toolchain"]
  Cargo --> Trunk["Trunk"]
  Trunk --> FrontApp["nudge-front-app"]
  FrontApp --> FrontCore["front-core"]
  FrontApp --> FrontUI["front-ui"]
  FrontCore --> WASM["wasm32-unknown-unknown"]
  FrontUI --> WASM
  FrontApp --> WASM
```

Important relationships:

- The workspace root intentionally excludes crates that require extra toolchains.
- `nudge-front-app` depends on `nudge-front-core` and `nudge-front-ui` through local path dependencies.
- Trunk owns the WASM build, including version-pinned wasm-bindgen.
- The server and Tauri shell remain external dependencies of the frontend at runtime.

**Diagram sources**
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [front-app Cargo.toml:13-23](file://rust/crates/front-app/Cargo.toml#L13-L23)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)

**Section sources**
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [front-app Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)

## Performance Considerations
Optimizations already visible in the frontend bundle:

- Production builds use Trunk's release mode.
- Stylesheets and fonts are emitted as static assets instead of being fetched from npm at runtime.
- The page avoids inline heavy initialization by waiting for the Trunk hydration event.
- The drawer tab collapsed state initializes synchronously from `match_media`, then updates reactively through a registered event listener.

For future Tauri packaging, recommended considerations include:

- Enable gzip or Brotli compression for text assets where the bundling step supports it.
- Set appropriate cache headers so the browser caches immutable assets.
- Keep the initial HTML small and defer large dynamic routes.
- Measure first paint in the native shell because WebViews can differ from headless browsers.
- Avoid embedding large binaries in the desktop bundle unless necessary.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
Common issues and their likely causes:

| Symptom | Likely cause | Resolution |
|---|---|---|
| Frontend does not start | `trunk` or `cargo-tauri` not installed | Install both toolchains before Wave 5 development |
| No WASM output | Missing `wasm32-unknown-unknown` target | Add the target with the Rust toolchain |
| Trunk cannot bind port | Default `127.0.0.1:8080` is occupied | Change address/port in Trunk configuration or stop another process |
| Icons or fonts missing | Assets were not copied during build | Ensure `dist` contains copied fonts and assets from `assets/` |
| Frontend cannot reach server | Server URL mismatch | Confirm the server is running and the frontend is pointing at the correct URL |
| Desktop shell not available | `crates/desktop` is excluded until Wave 5 | Follow the MAP prerequisites and install Tauri toolchain |
| Drawer tabs do not collapse | Custom media query listener failed silently | Inspect whether `window.match_media` resolves for `(max-width: 768px)` in the webview environment |
| Tabs never activate | Route path mismatch | Check that `use_url().path()` returns the route prefix matching `/settings*` |
| Tab labels do not expand | Active tab CSS selector not applied | Verify the `.drawer-tab.is-active` class is rendered alongside `aria-current` |

Relevant diagnostics from the repository:

- The README quick start assumes the server and database are already up.
- The MAP explicitly lists Trunk and `cargo-tauri` as not installed.
- The front-app page emits a noscript fallback, making it easy to detect whether the HTML was loaded at all.
- The frontend listens for `TrunkApplicationStarted` before calling `wasm_start()`, so missing Trunk events indicate a broken build or resource load.
- `index.html` registers `assets/drawer-tabs.css`, so the stylesheet is part of the Trunk build pipeline and not optional.

```mermaid
flowchart TD
  Issue["Frontend issue"] --> IsHTML["Can browser load index.html?"]
  IsHTML -->|No| CheckAssets["Check Trunk copy-file hooks and asset paths"]
  IsHTML -->|Yes| CanRunWASM{"Is wasm_start called?"}
  CanRunWASM -->|No| CheckTrunk["Verify TrunkApplicationStarted event and build output"]
  CanRunWASM -->|Yes| ServerReachable["Can frontend reach the server?"]
  ServerReachable -->|No| ConfigureURL["Fix SERVER_BASE_URL or network settings"]
  ServerReachable -->|Yes| RendererIssue["Inspect WebEngine dev tools and Tauri logs"]
```

**Diagram sources**
- [index.html:82-89](file://rust/crates/front-app/index.html#L82-L89)
- [index.html:84-85](file://rust/crates/front-app/index.html#L84-L85)
- [MAP.md:16-19](file://rust/MAP.md#L16-L19)
- [README.md:68-94](file://README.md#L68-L94)

**Section sources**
- [README.md:68-94](file://README.md#L68-L94)
- [MAP.md:16-19](file://rust/MAP.md#L16-L19)
- [index.html:82-89](file://rust/crates/front-app/index.html#L82-L89)
- [index.html:84-85](file://rust/crates/front-app/index.html#L84-L85)

## Conclusion
Nudge's current desktop integration is a well-defined stepping stone toward a full Tauri 2 bundle. The frontend and Trunk pipeline are implemented and ready to produce static assets from the Leptos CSR application. The Tauri shell, packaging, signing, and distribution steps are documented conceptually but are not yet present in the workspace because the required toolchains have not been installed.

The workspace layout now includes a Home/Settings tab switcher above drawer items. Its active state derives from route prefixes rather than arbitrary local flags, and its collapsed state follows a `max-width: 768px` breakpoint with clear visual feedback for both accessibility and reduced-motion preferences. Because the selected mode still triggers normal Leptos router navigation, the tabs fit cleanly into the existing HTTP-first integration without introducing special desktop IPC.

Until Wave 5 completes, the safest assumption is:

- Build the frontend with Trunk.
- Serve or package the resulting static bundle with Tauri later.
- Communicate with the Rust server over ordinary HTTP.
- Treat filesystem and platform features as narrow, capability-gated extensions when the Tauri crate is added.
- Test drawer tab switching against both normal-width layouts and the collapsed mobile-style layout.