# Design Tokens & Theme System

<cite>
**Referenced Files in This Document**
- [color.rs](file://rust/crates/front-ui/src/icons/color.rs)
- [icon_states.css](file://rust/crates/front-app/assets/icon-states.css)
- [capture-icon-colors.mjs](file://rust/tools/capture-icon-colors.mjs)
- [port-2026-12-01.json](file://rust/parity/icons/port-2026-12-01.json)
- [port-before-2026-12-01.json](file://rust/parity/icons/port-before-2026-12-01.json)
- [reference-2026-12-01.json](file://rust/parity/icons/reference-2026-12-01.json)
- [style.css](file://rust/crates/front-app/assets/style.css)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [theme.rs](file://rust/crates/front-ui/src/components/theme.rs)
- [tokens.rs](file://rust/crates/front-ui/src/tokens.rs)
- [generated.rs](file://rust/crates/front-ui/src/tokens/generated.rs)
- [gen-tokens.py](file://rust/crates/front-ui/tools/gen_tokens.py)
- [gen-tokens.rs](file://rust/crates/front-ui/src/bin/gen-tokens.rs)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [animations.css](file://rust/crates/front-app/assets/animations.css)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Design Token Catalog](#design-token-catalog)
6. [Icon Color Mapping and Semantic Tokens](#icon-color-mapping-and-semantic-tokens)
7. [IconButton Visual State Styles](#iconbutton-visual-state-styles)
8. [Runtime Theming With Leptos](#runtime-theming-with-leptos)
9. [Token Generation Pipeline](#token-generation-pipeline)
10. [Relationship Between CSS Variables and Rust Constants](#relationship-between-css-variables-and-rust-constants)
11. [Using Tokens in Components](#using-tokens-in-components)
12. [Custom Themes and Overrides](#custom-themes-and-overrides)
13. [Animation Keyframes](#animation-keyframes)
14. [Performance Characteristics](#performance-characteristics)
15. [Troubleshooting Guide](#troubleshooting-guide)
16. [Conclusion](#conclusion)

## Introduction

Nudge’s design system is built around a single idea: visual design values live as CSS custom properties, are parsed once into Rust constants for validation and build-time generation, and are exposed through a small theme layer that can swap light and dark themes at runtime.

The system has two complementary sides:

| Side | Responsibility |
| --- | --- |
| CSS fixture layer | Provides theme source files containing CSS custom properties named `--t-*`. |
| Rust layer | Generates type-safe tables, token lookup helpers, icon color mappings, and final CSS bundles from those fixtures. |

This separation lets designers edit design-token fixtures without changing component code, while giving Rust code compile-time access to token metadata such as counts, hue names, spacing steps, and token declarations. It also centralizes the relationship between UI icons, semantic colors, and Twenty 2.61 font tokens so they cannot drift out of sync with the generated CSS.

## Project Structure

The design token implementation lives mainly in the `front-ui` crate, while the application bundle consumes generated CSS under `front-app`. New icon-color and icon-button state concerns now span both the UI token layer and the app-level CSS.

```mermaid
graph TB
    Fixtures["Design Token Fixtures<br/>theme-light.css<br/>theme-dark.css"] --> Python["gen_tokens.py"]
    Python --> GeneratedRs["Rust Token Tables<br/>src/tokens/generated.rs"]
    GeneratedRs --> RustTokens["Token API<br/>src/tokens.rs"]
    RustTokens --> IconColors["Icon Color Mappings<br/>src/icons/color.rs"]
    IconColors --> ParityChecks["Icon parity tests"]
    GeneratedRs --> BinGenerator["CSS Generator CLI<br/>bin/gen-tokens.rs"]
    BinGenerator --> AppCss["Bundle CSS<br/>assets/tokens-light.css<br/>assets/tokens-dark.css"]
    BinGenerator --> ThemeGenerated["Generated Theme Sheet<br/>theme/generated/*.css"]
    AppCss --> Runtime["ThemeScope Component<br/>components/theme.rs"]
    Runtime --> AppStyles["App-level component styles<br/>assets/style.css<br/>assets/icon-states.css"]
```

**Diagram sources**
- [gen_tokens.py:1-122](file://rust/crates/front-ui/tools/gen_tokens.py#L1-L122)
- [generated.rs:1-20](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L20)
- [tokens.rs:1-195](file://rust/crates/front-ui/src/tokens.rs#L1-L195)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [gen-tokens.rs:1-21](file://rust/crates/front-ui/src/bin/gen-tokens.rs#L1-L21)
- [theme.rs:1-155](file://rust/crates/front-ui/src/components/theme.rs#L1-L155)

Key locations:

| Path | Role |
| --- | --- |
| `rust/crates/front-ui/fixtures/theme-light.css` | Source fixture for the light theme. |
| `rust/crates/front-ui/fixtures/theme-dark.css` | Source fixture for the dark theme. |
| `rust/crates/front-ui/src/tokens/generated.rs` | Rust constants derived from the fixtures. |
| `rust/crates/front-ui/src/tokens.rs` | Public token API and CSS string generator. |
| `rust/crates/front-ui/src/icons/color.rs` | Centralized icon color mappings and scheme assertions. |
| `rust/crates/front-ui/src/bin/gen-tokens.rs` | Cargo binary that produces CSS bundles. |
| `rust/crates/front-app/assets/tokens-light.css` | Final light-theme CSS loaded by the app. |
| `rust/crates/front-app/assets/tokens-dark.css` | Final dark-theme CSS loaded by the app. |
| `rust/crates/front-app/assets/icon-states.css` | IconButton and toolbar icon state styles. |
| `rust/crates/front-app/assets/style.css` | Core app-level token usage for buttons, inputs, badges, table, and forms. |
| `rust/crates/front-ui/src/components/theme.rs` | Leptos runtime theme context. |
| `rust/tools/capture-icon-colors.mjs` | Parity capture script for icon color token resolution. |
| `rust/crates/front-app/src/record_index.rs` | Record index toolbar using active-style button states. |

**Section sources**
- [tokens.rs:1-195](file://rust/crates/front-ui/src/tokens.rs#L1-L195)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [theme.rs:1-155](file://rust/crates/front-ui/src/components/theme.rs#L1-L155)

## Core Components

### Token API Module

The `tokens` module is the central interface to design tokens. It provides:

- A `Scheme` enum representing light and dark themes.
- Static token tables imported from generated Rust code.
- Lookup helpers for colors, spacing, border radius, shadows, fonts, font sizes, font weights, and layout tokens.
- CSS generation functions that emit `.light` or `.dark` CSS blocks with all variables.

The module does not store mutable state. It converts identifiers such as hue names and step numbers into token variable names like `--t-color-{hue}` or `--t-spacing-{step}` and then looks up the corresponding static value.

### Theme Scope Component

The `ThemeScope` Leptos component wraps the application and applies the active scheme:

- Adds a `light` or `dark` class to its root element.
- Writes `color-scheme: light` or `color-scheme: dark` as inline style.
- Stores the current `ThemeState` in Leptos context using `provide_context`.
- Exposes helper methods for toggling, determining the active sheet name, and producing theme-related class and style strings.

```mermaid
sequenceDiagram
    participant User as "User"
    participant State as "ThemeState"
    participant Scope as "ThemeScope"
    participant Root as "Root Element"
    
    User->>State: Toggle theme
    State->>State: swapped()
    State-->>Scope: New Scheme
    Scope->>Root: Set class = "light"|"dark"
    Scope->>Root: Set color-scheme style
    Scope->>Scope: provide_context(ThemeState)
```

**Diagram sources**
- [theme.rs:56-105](file://rust/crates/front-ui/src/components/theme.rs#L56-L105)

### Icon Color Mapping Module

The `icons::color` module centralizes the mapping from Twenty-style semantic token names to Nudge’s `--t-*` CSS variables. It exposes:

- Five font-visibility tokens: `FONT_PRIMARY`, `FONT_SECONDARY`, `FONT_TERTIARY`, `FONT_LIGHT`, `FONT_EXTRA_LIGHT`.
- Four semantic palette tokens: `ACCENT_BLUE` (`--t-color-blue`), `DANGER_RED` (`--t-color-red11`), `SEMANTIC_GREEN` (`--t-color-green9`), and `SEMANTIC_PURPLE` (`--t-color-purple11`).
- The public `ICON_COLORS` array containing every declared icon color.
- A `resolves` function that asserts each mapped variable exists in both light and dark token tables through the shared token lookup.

Tests assert:

- Each icon color constant equals its expected `var(--t-...)` value.
- Every entry in `ICON_COLORS` resolves in both schemes.
- An unknown token does not resolve.

**Section sources**
- [tokens.rs:62-123](file://rust/crates/front-ui/src/tokens.rs#L62-L123)
- [theme.rs:16-105](file://rust/crates/front-ui/src/components/theme.rs#L16-L105)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)

## Architecture Overview

The design token architecture follows a layered design:

```mermaid
graph LR
    subgraph "Source Layer"
        LightFixture["fixtures/theme-light.css"]
        DarkFixture["fixtures/theme-dark.css"]
    end
    
    subgraph "Python Transformation"
        Parser["gen_tokens.py<br/>Parse fixtures"]
    end
    
    subgraph "Rust Generation"
        GenConsts["src/tokens/generated.rs<br/>Static token tables"]
        TokenApi["src/tokens.rs<br/>Token API + CSS generator"]
        CssBin["bin/gen-tokens.rs<br/>Emit CSS files"]
    end
    
    subgraph "Icon Color Surface"
        ColorModule["src/icons/color.rs<br/>Semantic icon colors"]
        ParityCapture["tools/capture-icon-colors.mjs"]
        FixtureJson["parity/icons/*-2026-12-01.json"]
    end
    
    subgraph "Application Runtime"
        ThemeComponent["components/theme.rs<br/>ThemeScope + ThemeState"]
        BundleCss["front-app/assets/tokens-*.css"]
        AppStyles["front-app/assets/style.css<br/>icon-states.css"]
        AnimationCss["front-app/assets/animations.css"]
    end
    
    LightFixture --> Parser
    DarkFixture --> Parser
    Parser --> GenConsts
    GenConsts --> TokenApi
    TokenApi --> CssBin
    CssBin --> BundleCss
    TokenApi --> ColorModule
    ParityCapture --> FixtureJson
    ColorModule -. uses .-> BundleCss
    ThemeComponent --> BundleCss
    ThemeComponent --> AppStyles
    ThemeComponent -. uses .-> AnimationCss
```

**Diagram sources**
- [gen_tokens.py:75-122](file://rust/crates/front-ui/tools/gen_tokens.py#L75-L122)
- [generated.rs:1-20](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L20)
- [tokens.rs:149-195](file://rust/crates/front-ui/src/tokens.rs#L149-L195)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)
- [capture-icon-colors.mjs:1-119](file://rust/tools/capture-icon-colors.mjs#L1-L119)
- [gen-tokens.rs:1-21](file://rust/crates/front-ui/src/bin/gen-tokens.rs#L1-L21)
- [theme.rs:64-105](file://rust/crates/front-ui/src/components/theme.rs#L64-L105)

The architecture separates concerns cleanly:

1. Fixture files contain raw design tokens.
2. The Python script parses those fixtures into Rust tables.
3. The Rust token API exposes typed token lookups and generates CSS.
4. Icon color mappings connect semantic Twenty tokens to Nudge’s CSS variables.
5. A small CLI writes final CSS bundles used by the frontend.
6. A Leptos theme component switches active themes at runtime.
7. Parity captures verify that icons read the expected computed colors from the active theme.

## Design Token Catalog

All tokens use a common naming convention. Most start with the `--t-` prefix, where `t` stands for Nudge’s token system.

### Color Palette

Colors are organized by hue and step rather than ad hoc color names:

- Hue names include red, ruby, crimson, tomato, orange, amber, yellow, lime, grass, green, jade, mint, turquoise, cyan, sky, blue, iris, violet, purple, plum, pink, bronze, gold, brown, and gray.
- Each hue supports 13 steps, numbered `0` through `12`.
- Step `0` maps to a base color variable.
- Steps `1` through `12` map to scaled color variables.

The token API enforces this rule through `color_name`, which builds the expected CSS variable identifier before consulting the token table. The palette count is tracked by `TOKEN_COUNT_COLOR` and computed from the generated token tables.

### Typography Scale

Typography tokens use these categories:

| Category | Variable Prefix | Examples from Source |
| --- | --- | --- |
| Font family | `--t-font-...` | Accessible via `font(scheme, name)` |
| Font size | `--t-font-size-...` | Accessible via `font_size(scheme, step)` |
| Font weight | `--t-font-weight-...` | Accessible via `font_weight(scheme, weight)` |
| Line height | `--t-text-line-height-md` / `--t-text-line-height-lg` |
| Text icon sizing | `--t-text-icon-size-small` / `--t-text-icon-size-medium` |
| Strike thickness | `--t-text-icon-strike-light` / `--t-text-icon-strike-medium` / `--t-text-icon-strike-bold` |

Typography values come from the generated fixture data rather than hard-coded arrays, allowing design-tool exports to control the values.

### Spacing Units

Spacing uses a systematic numeric scale. The Rust side declares 33 explicit integer spacing steps from `0` to `32`, plus fractional stepping through `_0_5` and `_1_5` in the fixtures.

| Token Category | Example Identifiers |
| --- | --- |
| Base spacing | `--t-spacing-0` ... `--t-spacing-32` |
| Fractional spacing | `--t-spacing-0_5`, `--t-spacing-1_5` |
| Structural spacing | `--t-between-siblings-gap`, `--t-table-horizontal-cell-margin`, `--t-table-horizontal-cell-padding` |
| Layout dimensions | `--t-modal-size-*-width`, `--t-side-panel-width` |

Spacing is represented both statically and through CSS. For example, the generated fixture contains `0px`, `4px`, `8px`, `12px`, `16px`, `20px`, and continues through larger increments up to `128px`.

### Border Radius Values

Border radius tokens share the `--t-border-radius-` prefix. The token module defines six supported squircle radius keys:

- `--t-border-radius-xs`
- `--t-border-radius-sm`
- `--t-border-radius-md`
- `--t-border-radius-lg`
- `--t-border-radius-xl`
- `--t-border-radius-xxl`

There is also a separate “doubled” squircle radius behavior for modern browsers supporting `corner-shape: squircle`. That doubling is handled by the `SQUIRCLE_DOUBLING` table, which pairs each basic radius with a smaller base value and a larger doubled value under the `@supports (corner-shape: squircle)` block.

The tests verify that certain pill-like tokens must not be doubled, including explicitly named pill styles and round-sized tokens.

### Z-Index Layers

Z-index tokens are present in the generated fixtures. Notably, the fixtures define `--t-last-layer-z-index` with a very large integer value. This indicates that Nudge uses higher z-index layers for overlays such as modals, popovers, dialogs, menus, tooltips, and similar UI elements.

```mermaid
flowchart TD
    Start(["UI Layer Needs Z-Index"]) --> UseBase["Use base compositional z-indexes"]
    UseBase --> CheckDepth{"Overlay Depth"}
    CheckDepth -->|Normal UI| Moderate["Lower z-index"]
    CheckDepth -->|Modals/Dialogs/Tooltips| High["High z-index"]
    CheckDepth -->|Final Overlay| Last["--t-last-layer-z-index"]
```

**Diagram sources**
- [theme.rs:11-31](file://rust/crates/front-ui/src/components/theme.rs#L11-L31)

### Animation Tokens and Keyframes

Animation behavior is split between runtime animation tokens and bundled keyframe definitions:

- **Animation duration tokens**: `--t-animation-duration-instant`, `--t-animation-duration-fast`, `--t-animation-duration-normal`, `--t-animation-duration-slow`.
- **Animation keyframes**: Bundled through `assets/animations.css` and verified by an assertion in the front-end entry point that expects 89 `@keyframes` rules.

The animation tool pipeline reads existing CSS output, extracts keyframes and animation/transition rules, and helps normalize animations for parity testing. The tests assert that important animation behaviors are included, including reduced-motion support.

## Icon Color Mapping and Semantic Tokens

### Centralized Twenty Token Mapping

Twenty 2.61’s visual model uses font visibility levels and semantic color roles. In Nudge, those concepts are expressed through five font tokens and four semantic palette tokens:

| Semantic Meaning | Nudge Variable | Used By |
| --- | --- | --- |
| Primary text/foreground color | `--t-font-color-primary` | Main content, page titles, default icon stroke |
| Secondary text/foreground color | `--t-font-color-secondary` | Default IconButton icon |
| Tertiary text/foreground color | `--t-font-color-tertiary` | Less prominent iconography such as chevron dividers |
| Light foreground color | `--t-font-color-light` | Subtle visual elements |
| Extra-light foreground color | `--t-font-color-extra-light` | Very subtle accents or backgrounds |
| Accent blue | `--t-color-blue` | Interactive accent color |
| Danger red | `--t-color-red11` | Destructive actions and error semantics |
| Semantic green | `--t-color-green9` | Success and positive semantics |
| Semantic purple | `--t-color-purple11` | Additional semantic role |

These relationships are captured as Rust string constants rather than scattered `var(--t-...)` literals throughout components.

### Scheme-Resolved Assertion

The `ICON_COLORS` array is the single source of truth for icon colors. Its purpose is twofold:

1. Give components stable names for icon-related tokens.
2. Fail during unit testing if any of those tokens are removed or renamed in the theme fixtures.

The `resolves` helper strips `var(...)` wrappers, then checks whether the inner token name exists in both the light and dark generated token tables. This makes missing tokens a development-time issue instead of a runtime CSS fallback problem.

```mermaid
flowchart TD
    Declare["Declare semantic icon color constant<br/>e.g., ACCENT_BLUE"] --> ICONS["Add to ICON_COLORS array"]
    ICONS --> UnitTest["Test asserts resolved value matches var(--t-*)"]
    UnitTest --> Resolve["resolves() verifies both schemes"]
    Resolve --> TokenTable["LIGHT_TOKENS / DARK_TOKENS"]
    TokenTable --> Browser[".light/.dark CSS variables"]
```

**Diagram sources**
- [color.rs:1-50](file://rust/crates/front-ui/src/icons/color.rs#L1-L50)
- [tokens.rs:62-123](file://rust/crates/front-ui/src/tokens.rs#L62-L123)
- [generated.rs:11-25](file://rust/crates/front-ui/src/tokens/generated.rs#L11-L25)

### Parity Capture Evidence

The `tools/capture-icon-colors.mjs` script validates icon colors against the live browser, capturing:

- Root-level token values for `--t-font-color-primary`, `--t-font-color-secondary`, `--t-font-color-tertiary`, `--t-font-color-light`, `--t-font-color-extra-light`, `--t-color-blue`, and `--t-color-red11`.
- Computed `color` and SVG `stroke` values for configured probes.
- Whether each probe node was found, including the SVG element and any inline stroke attribute.

The parity fixture `rust/parity/icons/port-2026-12-01.json` shows the captured shape after the change landed, while `rust/parity/icons/port-before-2026-12-01.json` and `rust/parity/icons/reference-2026-12-01.json` show pre-change and upstream reference snapshots. The before snapshot includes additional view-type and view-chevron icon entries; the updated snapshot reflects the stabilized ported surface with an `app_icon_button` entry and a workspace chevron whose stroke comes from `var(--t-font-color-tertiary)`.

**Section sources**
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)
- [capture-icon-colors.mjs:1-119](file://rust/tools/capture-icon-colors.mjs#L1-L119)
- [port-2026-12-01.json:1-66](file://rust/parity/icons/port-2026-12-01.json#L1-L66)
- [port-before-2026-12-01.json:1-60](file://rust/parity/icons/port-before-2026-12-01.json#L1-L60)
- [reference-2026-12-01.json:1-35](file://rust/parity/icons/reference-2026-12-01.json#L1-L35)

## IconButton Visual State Styles

### Rest, Hover, Active, and Disabled States

The app-level stylesheet `assets/icon-states.css` defines consistent visual states for the `IconButton` component, targeting `.t-iconButton-button`:

| Selector Fragment | Behavior |
| --- | --- |
| Default | Sets icon color to `--t-font-color-secondary`. |
| `:hover:not(:disabled)` | Applies a background using `--t-background-tertiary`. |
| `:active:not(:disabled)` | Applies a stronger background using `--t-background-quaternary`. |
| `[data-variant="ghost"]:hover` | Uses `--t-background-transparent-light`. |
| `[data-variant="ghost"]:active` | Uses `--t-background-transparent-medium`. |
| `[data-variant="soft"]:hover` | Uses `--t-background-transparent-medium`. |
| `[data-variant="soft"]:active` | Uses `--t-background-transparent-strong`. |
| `:disabled` | Reduces opacity and sets `cursor: not-allowed`. |

Solid variant buttons invert their text color with `--t-font-color-inverted` when in solid mode. Ghost and soft variants remain transparent but become more visible on hover and active states through their respective transparency tokens.

### Accent, Danger, and Success Variants

Non-solid colored variants use semantic colors rather than primary text tokens:

| Variant Attribute | Foreground Color | Hover / Active Background |
| --- | --- | --- |
| `data-color="accent"` | `--t-color-blue` | Accent tertiary → accent secondary |
| `data-color="danger"` | `--t-color-red11` | Danger background `--t-color-red3` |
| `data-color="success"` | `--t-color-green9` | Success tinted background |

These values align the rendered button appearance with the semantic meanings defined in `icons/color.rs` — particularly `ACCENT_BLUE`, `DANGER_RED`, and `SEMANTIC_GREEN`.

### Toolbar State for Filter and Sort Buttons

The record index toolbar reuses icon-button-style coloring for its action buttons. The stylesheet adds:

- `.app-icon-button:active:not(:disabled)` using `--t-background-quaternary`.
- `.app-icon-button:disabled` with reduced opacity.
- `.record-index-toolbar-button[data-active]` using `--t-color-blue` for text and `--t-accent-tertiary` for background.
- `.record-index-toolbar-button[data-active]:hover:not(:disabled)` using a stronger `--t-accent-secondary`.

The owning markup attaches `class="record-index-toolbar-button"` to Filter, Sort, and Options buttons, toggles `data-active` based on applied filters and active sort, and marks the element as disabled when column changes are pending.

```mermaid
flowchart TD
    Render["Render record index toolbar"] --> Button["record-index-toolbar-button"]
    Button --> IsActive{"Has applied filters<br/>or active sort?"}
    IsActive -->|Yes| Active["Add data-active"]
    IsActive -->|No| Idle["Keep data-active unset"]
    Active --> BlueAccent["Color: --t-color-blue<br/>Background: --t-accent-tertiary"]
    Active --> HoverActive["Hover: --t-accent-secondary"]
    Idle --> Neutral["Default icon/button color"]
```

**Diagram sources**
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [record_index.rs:2437-2447](file://rust/crates/front-app/src/record_index.rs#L2437-L2447)

**Section sources**
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [record_index.rs:2437-2447](file://rust/crates/front-app/src/record_index.rs#L2437-L2447)
- [style.css:28-120](file://rust/crates/front-app/assets/style.css#L28-L120)

## Runtime Theming With Leptos

### Active Class Switching

The runtime theming strategy is intentionally lightweight:

1. `ThemeState` stores the current `Scheme`.
2. `ThemeScope` renders a root element with either `class="light"` or `class="dark"`.
3. The same class controls both CSS variable activation and CSS `color-scheme`.
4. Other components read the active theme only through provided context when they need programmatic logic.

```mermaid
stateDiagram-v2
    [*] --> Light
    Light --> Dark : "swapped()"
    Dark --> Light : "swapped()"
    Light : "class=\\\"light\\\"<br/>color-scheme: light"
    Dark : "class=\\\"dark\\\"<br/>color-scheme: dark"
```

**Diagram sources**
- [theme.rs:64-105](file://rust/crates/front-ui/src/components/theme.rs#L64-L105)

### Theme State Mutability

The test suite verifies that:

- A light scheme class becomes `light`.
- A dark scheme class becomes `dark`.
- `swapped()` returns the opposite scheme.
- `active_sheet()` returns the matching CSS filename.

This keeps the theme API predictable without requiring complex reactivity just to toggle classes on the root element.

### How the App Uses Theme Data

The app’s entry point mounts `App` at startup. At build time, the generated CSS bundles are included as assets. At runtime, the CSS sheets select variables based on the presence of `.light` or `.dark` on the DOM tree. The `ThemeScope` component owns that class.

```mermaid
sequenceDiagram
    participant Loader as "Page Loader"
    participant Main as "app main"
    participant Theme as "ThemeScope"
    participant Styles as "tokens-light.css / tokens-dark.css"
    participant AppStyles as "style.css / icon-states.css"
    participant Renderer as "Components"
    
    Loader->>Main: Initialize WASM / app
    Main->>Theme: Render with current Scheme
    Theme->>Renderer: Provide ThemeState context
    Theme->>Styles: Activate selectors .light or .dark
    Theme->>AppStyles: Activate selector-based icon and toolbar states
    Renderer->>Styles: Read --t-* variables
```

**Diagram sources**
- [main.rs:24-58](file://rust/crates/front-app/src/main.rs#L24-L58)
- [theme.rs:64-105](file://rust/crates/front-ui/src/components/theme.rs#L64-L105)
- [tokens-light.css:1-20](file://rust/crates/front-app/assets/tokens-light.css#L1-L20)
- [tokens-dark.css:1-20](file://rust/crates/front-app/assets/tokens-dark.css#L1-L20)
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)

**Section sources**
- [theme.rs:16-155](file://rust/crates/front-ui/src/components/theme.rs#L16-L155)
- [main.rs:1-74](file://rust/crates/front-app/src/main.rs#L1-L74)

## Token Generation Pipeline

### Python Fixture Parser

The Python generator reads two fixtures:

- `theme-light.css`
- `theme-dark.css`

It parses:

1. Regular token declarations inside `@layer twenty-ui { .light|dark { ... } }`.
2. Squircle corner-shape rules inside `@supports (corner-shape: squircle)`.

```mermaid
flowchart TD
    Start(["Read theme-light.css<br/>and theme-dark.css"]) --> ParseLight["Parse light scheme declarations"]
    Start --> ParseDark["Parse dark scheme declarations"]
    ParseLight --> ParseSupports["Parse squircle rules"]
    ParseDark --> ParseSupports
    ParseSupports --> Validate["Assert no duplicate keys per scheme"]
    Validate --> EmitConsts["Write TOKEN_COUNT_* constants"]
    EmitConsts --> EmitTables["Write LIGHT_TOKENS / DARK_TOKENS"]
    EmitTables --> EmitSquircle["Write LIGHT_SQUIRCLE / DARK_SQUIRCLE"]
    EmitSquircle --> Done(["Wrote generated.rs"])
```

**Diagram sources**
- [gen_tokens.py:1-122](file://rust/crates/front-ui/tools/gen_tokens.py#L1-L122)

Important behaviors:

- Declarations are collected as `(variable_name, value_string)` tuples.
- Multiline CSS values are joined.
- Duplicate light/dark keys are rejected.
- Counts for light tokens, dark tokens, color tokens, spacing tokens, hues, and hue steps are emitted.
- Output Rust strings escape backslashes, quotes, newlines, tabs, and carriage returns.

### Rust CSS Generator

The Rust binary `bin/gen-tokens.rs` calls `generate_css(Scheme::Light)` and `generate_css(Scheme::Dark)` and writes the result under `theme/generated`:

- `theme/generated/tokens-light.css`
- `theme/generated/tokens-dark.css`

The same logic is mirrored into the app asset directory so the production bundle includes both files.

### Generated Rust Token Tables

The generated file begins with constant counts and proceeds to full token declaration arrays. Both light and dark versions currently have the same number of tokens: 1,003 each according to the generated counts.

**Section sources**
- [gen_tokens.py:12-122](file://rust/crates/front-ui/tools/gen_tokens.py#L12-L122)
- [gen-tokens.rs:1-21](file://rust/crates/front-ui/src/bin/gen-tokens.rs#L1-L21)
- [generated.rs:1-20](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L20)

## Relationship Between CSS Variables and Rust Constants

The relationship is one-way and build-oriented:

| Layer | Represents | Purpose |
| --- | --- | --- |
| CSS fixture | `--t-color-*`, `--t-spacing-*`, `--t-border-radius-*`, etc. | Authoritative design token source. |
| Generated Rust table | Static `[(&str, &str)]` arrays | Compile-time reflection over tokens. |
| Token API functions | Lookups by semantic name or computed identifier | Safe runtime accessors. |
| Icon color constants | String wrappers around `var(--t-*)` | Centralized Twenty/Nudge mapping. |
| Generated CSS bundle | `.light` / `.dark` CSS blocks | Browser-ready variables. |

Example relationships observable in the codebase:

- `HUES` array in `tokens.rs` matches the expected hue names used by `color_name`.
- `HUE_STEPS` declares valid step values from `0` to `12`.
- `spacing_name` maps spacing steps to variable names.
- `radius` constructs `--t-border-radius-{size}` and looks it up in the token table.
- `color_count` mirrors `TOKEN_COUNT_COLOR`.
- `ICON_COLORS` maps Twenty semantic icons to `--t-font-color-*` and `--t-color-*` variables validated by the shared token lookup.

```mermaid
graph LR
    Identifier["Semantic Request<br/>hue, step, name"] --> Builder["Name Builder<br/>color_name / spacing_name"]
    Builder --> Selector["--t-* Variable Name"]
    Selector --> Table["LIGHT_TOKENS / DARK_TOKENS"]
    Table --> Value["CSS Value String"]
    Value --> Style["CSS Custom Property"]
    
    IconToken["Icon color constant<br/>ACCENT_BLUE / FONT_SECONDARY"] --> VarWrapper["var(--t-*)"]
    VarWrapper --> IconStyle["IconButton / icon state styles"]
```

**Diagram sources**
- [tokens.rs:84-147](file://rust/crates/front-ui/src/tokens.rs#L84-L147)
- [generated.rs:11-25](file://rust/crates/front-ui/src/tokens/generated.rs#L11-L25)
- [color.rs:1-50](file://rust/crates/front-ui/src/icons/color.rs#L1-L50)

This means components do not typically hard-code pixel values or palette decisions. Instead, they reference the generated design tokens, keeping style values centralized and testable.

**Section sources**
- [tokens.rs:8-147](file://rust/crates/front-ui/src/tokens.rs#L8-L147)
- [generated.rs:1-20](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L20)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)

## Using Tokens in Components

While many components consume tokens indirectly through generated CSS, the token API shows the intended usage pattern:

| Need | Recommended Access Method |
| --- | --- |
| Resolve a specific token name | `token(scheme, name)` |
| Resolve a color by hue and step | `color(scheme, hue, step)` |
| Get spacing in pixels | `spacing(scheme, step)` |
| Get border radius by size | `radius(scheme, size)` |
| Get shadow token | `shadow(scheme, name)` |
| Get font family | `font(scheme, name)` |
| Get font size step | `font_size(scheme, step)` |
| Get font weight | `font_weight(scheme, weight)` |
| Reference an icon semantic color | Use constants from `icons::color`, such as `FONT_SECONDARY` or `ACCENT_BLUE` |

A component can determine the current scheme from context if it needs conditional Rust-side behavior. However, most styling remains declarative: components rely on CSS variables defined under `.light` or `.dark`.

For example, using spacing tokens conceptually looks like computing a spacing variable and reading it in CSS through `var(--t-spacing-...)`. Using color tokens similarly avoids magic numbers in components. The newer icon surface goes further: icon colors should be referenced through centralized constants so their mapping to `--t-*` tokens is auditable by unit tests and parity captures.

**Section sources**
- [tokens.rs:123-147](file://rust/crates/front-ui/src/tokens.rs#L123-L147)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)

## Custom Themes and Overrides

### Creating a Custom Theme

To create a custom theme, follow the existing model:

1. Add a new pair of fixture files or extend the generation pipeline so your custom values are represented.
2. Keep variable names consistent with the `--t-*` convention.
3. If you need new tokens, update the relevant parser and generator paths.
4. Generate Rust constants with `gen_tokens.py`.
5. Run the Rust CSS generator binary to produce CSS bundles.
6. Introduce a new theme scope or context switcher in your application code.
7. If adding an icon semantic token, register it in `icons/color.rs` and add it to `ICON_COLORS`.

Existing custom theme fixtures exist under `rust/crates/front-ui/fixtures/theme-light.css` and `rust/crates/front-ui/fixtures/theme-dark.css`. These files are the canonical inputs for the Rust token generation step.

### Overriding Default Values

There are three primary override mechanisms:

#### CSS-Level Overrides

You can override tokens in CSS by defining later rules for the same `--t-*` variable under `.light` or `.dark`. Because the generated CSS is wrapped in `@layer twenty-ui`, consider how layering interacts with other CSS in the app.

For component-level overrides, attach variant attributes such as `data-variant`, `data-color`, or `data-active` and style selectors in the app stylesheet. The IconButton and record index toolbar patterns show how attributes drive state without changing Rust color logic.

#### Programmatic Override

Since tokens are applied as CSS custom properties, you can programmatically change variable values through DOM mutations or CSS styles. This is appropriate for features like user-specific overrides, dynamic accent colors, or preview modes. It should be used cautiously because global CSS variables affect the entire theme subtree.

#### Type-Safe Extension

If you add domain tokens not covered by the current Rust APIs, you may extend the generated tables or add a new lookup method in `tokens.rs`. If you add icon-facing semantic tokens, keep the Rust-to-CSS contract explicit in `icons/color.rs` and guard it with unit tests asserting `ICON_COLORS`.

### Squircle Corner Shape Behavior

Modern browsers supporting `corner-shape: squircle` receive a doubled radius value through the squircle table. The `SQUIRCLE_DOUBLING` map defines exact base and doubled values for each supported radius size. Fallback values use `superellipse(2.2)` unless overridden.

```mermaid
flowchart TD
    Start["Apply Border Radius Token"] --> CheckBrowser{"Browser supports<br/>corner-shape: squircle?"}
    CheckBrowser -->|Yes| Doubled["Use doubled squircle radius"]
    CheckBrowser -->|No| Fallback["Use default superellipse<br/>or CSS fallback"]
    Doubled --> Apply["Set corner-shape<br/>via CSS variable"]
    Fallback --> Apply
```

**Diagram sources**
- [tokens.rs:48-60](file://rust/crates/front-ui/src/tokens.rs#L48-L60)
- [tokens.rs:130-147](file://rust/crates/front-ui/src/tokens.rs#L130-L147)
- [theme.rs:7-31](file://rust/crates/front-ui/src/components/theme.rs#L7-L31)

**Section sources**
- [tokens.rs:44-195](file://rust/crates/front-ui/src/tokens.rs#L44-L195)
- [theme.rs:1-63](file://rust/crates/front-ui/src/components/theme.rs#L1-L63)
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)

## Animation Keyframes

Nudge includes a substantial set of animation keyframes bundled under `assets/animations.css`. The front-end test asserts:

- 89 keyframe rules exist.
- Known keyframe names appear, including spinner-like, shimmer, fade, cursor blink, and modal animation variants.
- Reduced-motion preferences are respected.
- Scoped animation attributes such as `[data-animation="modal"]` exist.

The animation generation tool reads CSS files, collects `@keyframes` rules, captures animation and transition declarations, distinguishes reduced-motion blocks, and assists with normalization across environments.

```mermaid
flowchart TD
    Sources["Existing Frontend CSS"] --> PostCSS["PostCSS AST Walk"]
    PostCSS --> Keyframes["Extract @keyframes"]
    PostCSS --> Rules["Extract animation/transition rules"]
    Rules --> Reduced["Detect prefers-reduced-motion"]
    Keyframes --> Output["Normalized Animation Catalog"]
    Reduced --> Output
```

**Diagram sources**
- [gen_animations.py:1-40](file://rust/crates/front-ui/tools/gen_animations.py#L1-L40)
- [main.rs:53-73](file://rust/crates/front-app/src/main.rs#L53-L73)

Although this document focuses on design tokens, the animation system belongs to the same broader theming surface because it participates in UI consistency and accessibility.

**Section sources**
- [main.rs:53-73](file://rust/crates/front-app/src/main.rs#L53-L73)
- [gen_animations.py:1-40](file://rust/crates/front-ui/tools/gen_animations.py#L1-L40)

## Performance Characteristics

### O(k) Token Lookup

Most token lookup methods scan static arrays to find a matching key. The time complexity for `token`, `color`, and similar helpers is proportional to the number of entries scanned. In practice:

- The generated token tables are read-only static data.
- Lookups happen during compilation or build time for CSS generation.
- Runtime rendering mostly reads already-applied CSS custom properties, avoiding expensive Rust-side token resolution.

### Build-Time CSS Generation

Generating CSS requires iterating through token tables and writing output files. This happens during the build step, not in the browser.

### Runtime Cost

Switching themes at runtime is low-cost because it changes:

- A root class attribute.
- A CSS `color-scheme` property.
- Leptos context.

The browser recalculates CSS based on CSS variable precedence and the active theme selector. No full-page reload is needed.

### Memory Footprint

The generated token tables are embedded as Rust constants. They remain in memory for the lifetime of the process, but the dominant CSS token payload comes from the browser’s stylesheet engine handling `--t-*` variables.

**Section sources**
- [tokens.rs:100-147](file://rust/crates/front-ui/src/tokens.rs#L100-L147)
- [theme.rs:64-105](file://rust/crates/front-ui/src/components/theme.rs#L64-L105)

## Troubleshooting Guide

### Generated Rust Tokens Mismatch CSS

Symptoms:

- Rust counts differ from what appears in the CSS fixture.
- A new token is available in CSS but missing from Rust code.

Resolution:

1. Regenerate `generated.rs` with `gen_tokens.py`.
2. Verify that fixture keys are unique per theme.
3. Confirm the Python script reads the correct fixture directory.

**Section sources**
- [gen_tokens.py:45-74](file://rust/crates/front-ui/tools/gen_tokens.py#L45-L74)
- [gen_tokens.py:99-122](file://rust/crates/front-ui/tools/gen_tokens.py#L99-L122)

### Theme Does Not Switch Classes

Symptoms:

- The root element still shows `light` or `dark`.
- Colors do not update after toggle.

Checklist:

- Ensure `ThemeScope` is rendering with the correct `Scheme`.
- Confirm the active class matches the expected selector `.light` or `.dark`.
- Inspect `color-scheme` style to confirm browser-native theme behavior.
- Verify CSS loading order and that the active theme file is available.

**Section sources**
- [theme.rs:56-105](file://rust/crates/front-ui/src/components/theme.rs#L56-L105)

### Missing Spacing or Color Tokens

Symptoms:

- A component uses a spacing or color token that resolves to `None`.

Likely causes:

- Invalid hue name.
- Invalid step greater than `12`.
- Incorrect token key passed to the Rust token lookup.
- Fixture changed but Rust was not regenerated.

Remediation:

- Validate hue against `HUES`.
- Validate step against `HUE_STEPS`.
- Rebuild generated tokens.

**Section sources**
- [tokens.rs:84-109](file://rust/crates/front-ui/src/tokens.rs#L84-L109)

### Squircle Radius Looks Unexpected

Symptoms:

- Rounded corners differ between devices or browsers.
- Borders appear too sharp or too smooth.

Explanation:

- Devices supporting `corner-shape: squircle` receive doubled radius values.
- Unsupported browsers fall back to standard CSS behavior.

Checks:

- Confirm the squircle key exists in the squircle table.
- Verify that pill-like and round-style tokens are intentionally excluded from doubling.

**Section sources**
- [theme.rs:7-31](file://rust/crates/front-ui/src/components/theme.rs#L7-L31)
- [theme.rs:107-155](file://rust/crates/front-ui/src/components/theme.rs#L107-L155)

### Icon Colors Do Not Match Expectations

Symptoms:

- An icon is too light, too dark, or uses the wrong semantic color.
- Icon parity capture differs between before and after snapshots.

Likely causes:

- A Twenty semantic token name changed.
- The corresponding `--t-font-color-*` or `--t-color-*` variable is missing.
- The icon style selector targets the wrong variant or state.
- The token captured by `capture-icon-colors.mjs` no longer matches `ICON_COLORS`.

Checks:

- Confirm the expected variable exists in both light and dark generated tables.
- Verify the `ICON_COLORS` test loop passes.
- Check whether the component uses the rest color `--t-font-color-secondary` or a semantic variant like `--t-color-blue`, `--t-color-red11`, or `--t-color-green9`.
- Compare parity fixtures under `rust/parity/icons/` and confirm whether the difference is intentional port stabilization.

**Section sources**
- [color.rs:1-64](file://rust/crates/front-ui/src/icons/color.rs#L1-L64)
- [capture-icon-colors.mjs:28-119](file://rust/tools/capture-icon-colors.mjs#L28-L119)
- [port-2026-12-01.json:1-66](file://rust/parity/icons/port-2026-12-01.json#L1-L66)
- [port-before-2026-12-01.json:1-60](file://rust/parity/icons/port-before-2026-12-01.json#L1-L60)

### IconButton or Toolbar States Appear Incorrect

Symptoms:

- Hover or active backgrounds are invisible.
- Filter or Sort buttons do not show the active blue accent.
- Disabled buttons retain interactive focus rings or incorrect cursors.

Checks:

- Confirm the target element has the expected attribute:
  - `data-variant="ghost"` or `"soft"` for transparent variants.
  - `data-color="accent"`, `"danger"`, or `"success"` for semantic variants.
  - `data-active=""` on toolbar buttons that represent applied state.
- Verify that the element is not `:disabled`.
- Confirm the active theme selector `.light` or `.dark` is present in the root tree, since `icon-states.css` styles depend on the surrounding theme.
- Inspect the parity capture screenshots and JSON outputs produced by `tools/capture-icon-colors.mjs`.

**Section sources**
- [icon_states.css:1-23](file://rust/crates/front-app/assets/icon-states.css#L1-L23)
- [record_index.rs:2437-2447](file://rust/crates/front-app/src/record_index.rs#L2437-L2447)

## Conclusion

Nudge’s design token system unifies three important goals:

1. **Centralized design values** — All tokens live as `--t-*` CSS variables, making the fixture files the single source of truth.
2. **Compile-time safety** — Python transforms those fixtures into Rust constants and counters, enabling tests and generators to validate token shape, and enabling icon color mapping tests to ensure Twenty semantic tokens stay synchronized with Nudge CSS variables.
3. **Runtime flexibility** — A simple Leptos theme component switches light and dark themes by updating DOM classes and CSS variables.

The recommended workflow is to treat the fixture files as design-source assets. Change values there first, regenerate Rust tokens, and let the generated CSS bundle carry those values to the browser. Components should consume tokens through established CSS variable patterns rather than hard-coded measurements. For icon-facing color choices, prefer the centralized constants in `icons/color.rs`, and use the documented icon state selectors in `assets/icon-states.css` for rest, hover, active, disabled, variant, and toolbar-activated states. This ensures consistent, maintainable UIs across light, dark, and future custom themes.