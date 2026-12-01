# Icon System & Integration

<cite>
**Referenced Files in This Document**   
- [icons.rs](file://rust/crates/front-ui/src/icons.rs)
- [custom.rs](file://rust/crates/front-ui/src/icons/custom.rs)
- [tests.rs](file://rust/crates/front-ui/src/icons/tests.rs)
- [lib.rs](file://rust/crates/front-ui/src/lib.rs)
- [TwentyIconDictionary.ts](file://rust/crates/front-ui/fixtures/TwentyIconDictionary.ts)
- [gen_icons.py](file://rust/crates/front-ui/tools/gen_icons.py)
- [gen_custom_icons.py](file://rust/crates/front-ui/tools/gen_custom_icons.py)
- [check-icon-catalog.sh](file://rust/tools/check-icon-catalog.sh)
- [generate-nudge-icons.py](file://rust/tools/generate-nudge-icons.py)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Icon Search and TwentyIconDictionary Mapping](#icon-search-and-twentyicongallerymapping)
8. [Generation Pipeline](#generation-pipeline)
9. [Custom Icon Creation Process](#custom-icon-creation-process)
10. [Icon Sizing, Coloring, and Accessibility](#icon-sizing-coloring-and-accessibility)
11. [Performance and Bundle Size Optimization](#performance-and-bundle-size-optimization)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)
14. [Appendices](#appendices)

## Introduction
This document explains the icon system in the project’s Rust frontend components. It covers two parallel tracks:

- Static SVG icons generated from the Twenty icon catalog.
- Dynamically generated custom brand, provider, illustration, and relation icons.

The system exposes a typed Rust icon API for Leptos components, a small runtime search resolver for static icons, shared sizing and stroke handling, accessibility attributes, and tests that validate registry integrity. TypeScript metadata under `fixtures` describes icon categories and business semantics; Rust code uses that metadata as a contract, although it does not import TypeScript files at runtime.

The key integration point is the build-time pipeline: Python generators pull icon sources from external artifacts and output generated Rust source files that are compiled into the front-end crate.

## Project Structure
The icon system lives primarily in `rust/crates/front-ui`, with supporting tooling under `rust/crates/front-ui/tools` and repository-wide helpers under `rust/tools`.

```mermaid
graph TB
    subgraph "Frontend UI Crate"
        Icons["Rust icon APIs<br/>src/icons.rs"]
        Custom["Custom icon generator output<br/>src/icons/custom.rs"]
        Tests["Icon system tests<br/>src/icons/tests.rs"]
        Dictionary["TypeScript icon dictionary<br/>fixtures/TwentyIconDictionary.ts"]
    end

    subgraph "Build-Time Tools"
        GenStatic["Generate static icons<br/>tools/gen_icons.py"]
        GenCustom["Generate custom icons<br/>tools/gen_custom_icons.py"]
        CheckCatalog["Regenerate and diff<br/>tools/check-icon-catalog.sh"]
        BrandPNGs["Brand PNG/ICO generator<br/>tools/generate-nudge-icons.py"]
    end

    GenStatic -->|"writes"<| Icons
    GenCustom -->|"writes"<| Custom
    Dictionary -->|"contract used by Rust object-icon mapping and tests"| Icons
    Dictionary -->|"contract used by Rust object-icon mapping and tests"| Tests
    CheckCatalog --> GenStatic
    CheckCatalog --> GenCustom
    BrandPNGs -->|"brand assets outside the icon system"| Icons
```

**Diagram sources**
- [icons.rs:1-200](file://rust/crates/front-ui/src/icons.rs#L1-L200)
- [custom.rs:1-358](file://rust/crates/front-ui/src/icons/custom.rs#L1-L358)
- [tests.rs:1-200](file://rust/crates/front-ui/src/icons/tests.rs#L1-L200)
- [TwentyIconDictionary.ts:1-200](file://rust/crates/front-ui/fixtures/TwentyIconDictionary.ts#L1-L200)
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)
- [gen_custom_icons.py:1-200](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L200)
- [gen_custom_icons.py:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)
- [check-icon-catalog.sh:1-12](file://rust/tools/check-icon-catalog.sh#L1-L12)
- [generate-nudge-icons.py:1-108](file://rust/tools/generate-nudge-icons.py#L1-L108)

**Section sources**
- [icons.rs:1-200](file://rust/crates/front-ui/src/icons.rs#L1-L200)
- [lib.rs:1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)
- [gen_custom_icons.py:1-200](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L200)
- [check-icon-catalog.sh:1-12](file://rust/tools/check-icon-catalog.sh#L1-L12)
- [generate-nudge-icons.py:1-108](file://rust/tools/generate-nudge-icons.py#L1-L108)

## Core Components

### Static Icon Registry
The static icon subsystem centers on a generated `ICON_DEFS` array and a lookup function:

- `IconDef` stores the upstream Rust identifier, Tabler name, viewBox, CSS class, a Twenty icon marker, and inline SVG content.
- `icon_def(name)` looks up an icon by Tabler kebab-case or PascalCase Rust-like name, normalizing Pascal cases to kebab names and falling back through a normalized prefix when needed.
- `OBJECT_ICONS` maps product entity keys such as `person`, `company`, `opportunity`, `task`, `note`, `view`, `workflow`, and agent-related keys to concrete Tabler icons.
- `object_icon(key)` returns the resolved Tabler name.
- `icon_class(def)` returns the icon’s CSS class string for styling.

Complexity:
- Lookup is logarithmic because `ICON_DEFS` is binary-searched after being sorted by `tabler_name`.
- Object mapping is linear over the small fixed list.

**Section sources**
- [icons.rs:20-74](file://rust/crates/front-ui/src/icons.rs#L20-L74)

### Custom Icon Catalog
Custom icons are generated into `custom.rs`. Each entry includes:

- Human-facing name and Rust component name.
- Preprocessed SVG markup.
- Width, height, optional original stroke width.
- Default size.
- Whether the icon supports stroke control.
- Color behavior mode: None, Stroke, or Root.
- Whether it is an illustration requiring special wrapping.

A registry function performs binary search on the sorted custom icon list, and a rendering helper adjusts root-level size, color, stroke-width, and illustration wrapper behavior.

**Section sources**
- [custom.rs:1-1113](file://rust/crates/front-ui/src/icons/custom.rs#L1-L1113)
- [gen_custom_icons.py:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)

### Shared Rendering Utilities
Common rendering behavior is defined once and reused:

- `IconStroke` chooses between small, medium, and large stroke widths.
- `render_icon` builds raw HTML strings for testing and performance-sensitive use cases.
- `Icon` is a Leptos component that renders `<svg>` with shared stroke behavior, class composition, `data-twenty-icon`, and accessibility props.
- `IconSparkle2` is a hand-written convenience component for one animated star-like icon.

**Section sources**
- [icons.rs:8-19](file://rust/crates/front-ui/src/icons.rs#L8-L19)
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [icons.rs:141-196](file://rust/crates/front-ui/src/icons.rs#L141-L196)

## Architecture Overview
At compile time, generators embed all icon data directly into Rust. At runtime, the frontend selects definitions through static tables and renders either direct SVG strings or Leptos elements. There is no dynamic fetch of icons in the UI layer; bundles contain only selected generated assets.

```mermaid
sequenceDiagram
    participant Dev as "Developer"
    participant Generator as "Python generator"
    participant OutputRS as "Generated Rust file"
    participant Compiler as "Rust compiler"
    participant Frontend as "Leptos frontend component"

    Dev->>Generator: Run generation pipeline
    Generator->>OutputRS: Write ICON_DEFS or CUSTOM_ICON_DEFS
    Compiler->>Compiler: Compile generated constants and components
    Frontend->>Frontend: Resolve icon via registry function
    Frontend->>Frontend: Build or render SVG using definition
```

**Diagram sources**
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)
- [gen_custom_icons.py:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)
- [icons.rs:20-196](file://rust/crates/front-ui/src/icons.rs#L20-L196)
- [custom.rs:1-358](file://rust/crates/front-ui/src/icons/custom.rs#L1-L358)

## Detailed Component Analysis

### Icon Resolver Flow
When a consumer asks for an icon by name, the resolver:

1. Binary searches `ICON_DEFS` using the given name.
2. If no match exists, strips any leading `Icon` prefix.
3. Normalizes PascalCase input by inserting dashes before uppercase letters and lowercasing them.
4. Performs another binary search using the normalized name.
5. Returns the corresponding definition or `None`.

```mermaid
flowchart TD
    Start(["Resolve icon name"]) --> TryExact["Binary search exact name"]
    TryExact --> Found{"Found?"}
    Found -->|Yes| ReturnDef["Return matching IconDef"]
    Found -->|No| Normalize["Strip prefix and normalize PascalCase to kebab-case"]
    Normalize --> TryNormalized["Binary search normalized name"]
    TryNormalized --> FoundNorm{"Found?"}
    FoundNorm -->|Yes| ReturnDef
    FoundNorm -->|No| ReturnNone["Return None"]
```

**Diagram sources**
- [icons.rs:37-74](file://rust/crates/front-ui/src/icons.rs#L37-L74)

**Section sources**
- [icons.rs:37-74](file://rust/crates/front-ui/src/icons.rs#L37-L74)

### Icon Rendering Flow
Both static and custom icon paths converge on a consistent rendered SVG shape:

```mermaid
flowchart TD
    Start(["Render call"]) --> Choose{"Static or custom icon?"}
    Choose -->|Static| SelectDef["Select IconDef by Tabler name"]
    Choose -->|Custom| SelectCustom["Select CustomIconDef by asset name"]
    SelectDef --> BuildSvgStatic["Apply size, viewBox, stroke, color, classes"]
    SelectCustom --> BuildSvgCustom["Normalize size, color mode, stroke, illustrations"]
    BuildSvgStatic --> Emit["Emit SVG element or HTML string"]
    BuildSvgCustom --> WrapIllustration{"Is illustration?"}
    WrapIllustration -->|Yes| ApplyWrapper["Apply illustration wrapper style"]
    WrapIllustration -->|No| Emit
    ApplyWrapper --> Emit
```

**Diagram sources**
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [custom.rs:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)

**Section sources**
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [custom.rs:200-358](file://rust/crates/front-ui/src/icons/custom.rs#L200-L358)

## Dependency Analysis

```mermaid
graph LR
    GenStatic["gen_icons.py"] --> GeneratedDefs["Generated ICON_DEFS"]
    GenCustom["gen_custom_icons.py"] --> CustomDefs["Generated CUSTOM_ICON_DEFS"]
    IconsRs["icons.rs"] --> GeneratedDefs
    IconsRs --> LibraryExports["UPSTREAM_TAG"]
    CustomRs["custom.rs"] --> CustomDefs
    TestsRs["tests.rs"] --> IconsRs
    TestsRs --> CustomRs
```

Key dependencies:

- `icons.rs` includes the generated static icon definitions and re-exports custom icon types.
- `custom.rs` depends on `IconStroke` from the parent module.
- `tests.rs` imports symbol surfaces from both modules and asserts registry ordering, counts, and resolution rules.
- Generators depend on external tools: Docker for static generation and GitHub CLI for custom assets.

**Diagram sources**
- [icons.rs:1-25](file://rust/crates/front-ui/src/icons.rs#L1-L25)
- [custom.rs:1-20](file://rust/crates/front-ui/src/icons/custom.rs#L1-L20)
- [tests.rs:1-40](file://rust/crates/front-ui/src/icons/tests.rs#L1-L40)
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)
- [gen_custom_icons.py:1-80](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L80)

**Section sources**
- [icons.rs:1-25](file://rust/crates/front-ui/src/icons.rs#L1-L25)
- [custom.rs:1-20](file://rust/crates/front-ui/src/icons/custom.rs#L1-L20)
- [tests.rs:1-40](file://rust/crates/front-ui/src/icons/tests.rs#L1-L40)

## Icon Search and TwentyIconDictionary Mapping
The TypeScript fixture `TwentyIconDictionary.ts` defines icon dictionary categories, labels, recommended usage guidance, keywords, and mappings between icon identifiers and Tabler names. Examples include:

- Data model icons: hierarchy, box, address-book.
- CRM icons: user, building-skyscraper, target-arrow, checkbox, notes.
- View and layout icons: table, layout-kanban, layout-list, filter, arrows-sort.

This fixture is a design contract rather than a runtime dependency of the Rust bundle. The Rust side validates its own mapping surface against representative entries and explicitly checks selected business keys:

- `tests.rs` asserts expected pairs for `person`, `company`, `opportunity`, `task`, `note`, `workflow`, and `agent`.
- `icons.rs` contains `OBJECT_ICONS`, which drives higher-level object icon selection in the app.

There is no separate `TwentyIconDictionary` Rust module in the repository; the documentation objective’s reference matches this fixture file’s role as the semantic icon taxonomy used across the project’s design and validation contracts.

Recommended process for adding a new business icon:

1. Add the appropriate entry in `TwentyIconDictionary.ts`.
2. Decide whether the icon should be backed by a static Tabler glyph or a custom brand/illustration.
3. For static glyphs, ensure the underlying Tabler name is covered by the generated catalog.
4. If a new business key is added, update the Rust `OBJECT_ICONS` mapping where applicable and add matching test expectations.
5. Keep the Figma and TypeScript descriptions aligned with the actual visual meaning of the icon.

```mermaid
flowchart TD
    TS["TwentyIconDictionary.ts category and keyword contract"] --> BusinessMeaning["Business concept such as person, company, view"]
    BusinessMeaning --> StaticGlyph{"Backed by static Tabler icon?"}
    StaticGlyph -->|Yes| MapObjectIcons["Update OBJECT_ICONS if required"]
    StaticGlyph -->|No| CustomAsset["Use custom icon asset"]
    MapObjectIcons --> ValidateTests["Validate via Rust tests"]
    CustomAsset --> ValidateTests
    ValidateTests --> Finalize["Keep TypeScript, Rust, and Figma semantics aligned"]
```

**Diagram sources**
- [TwentyIconDictionary.ts:1-200](file://rust/crates/front-ui/fixtures/TwentyIconDictionary.ts#L1-L200)
- [icons.rs:74-97](file://rust/crates/front-ui/src/icons.rs#L74-L97)
- [tests.rs:38-118](file://rust/crates/front-ui/src/icons/tests.rs#L38-L118)

**Section sources**
- [TwentyIconDictionary.ts:1-200](file://rust/crates/front-ui/fixtures/TwentyIconDictionary.ts#L1-L200)
- [icons.rs:74-97](file://rust/crates/front-ui/src/icons.rs#L74-L97)
- [tests.rs:38-118](file://rust/crates/front-ui/src/icons/tests.rs#L38-L118)

## Generation Pipeline

### Static Icon Generation
`gen_icons.py` generates the static icon table consumed by `icons.rs`. Its main responsibilities are:

1. Invoke a containerized Node script that extracts static markup from the bundled Twenty React icon components.
2. Extract:
   - Rust name.
   - Tabler kebab-name.
   - viewBox.
   - CSS class.
   - Twenty icon marker flag.
   - Inner SVG markup.
3. Sort entries by Tabler name.
4. Verify there are exactly 4,187 icons and that required wrapper icons are present.
5. Generate a Rust struct definition, a static `ICON_DEFS` array, catalog tag, count constant, and component wrappers for selected common icons.

```mermaid
sequenceDiagram
    participant User as "Developer"
    participant Python as "gen_icons.py"
    participant Docker as "TWENTY_REFERENCE_CONTAINER"
    participant Node as "Bundled Twenty icons"
    participant Output as "generated.rs"

    User->>Python: python gen_icons.py OUTPUT_RS
    Python->>Docker: Execute node extraction script
    Docker->>Node: Render static icon markup
    Node-->>Docker: Return parsed catalog
    Docker-->>Python: JSON catalog
    Python->>Python: Validate count and wrapper icons
    Python->>Output: Write struct, constants, and wrapper components
```

**Diagram sources**
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)

Important behavior:

- Wrapper names such as `user`, `users`, `mail`, `eye`, `eye-off`, `chevron-*`, `arrow-right`, `sun`, `moon`, `settings`, `building*`, `table`, `filter`, `lock`, `bell`, `target-arrow`, `checkbox`, `notes`, `settings-automation`, `lego`, and others receive auto-generated Leptos wrapper components delegating to the generic `Icon` component.
- The generated catalog tag encodes the version of Twenty and Tabler, allowing downstream checks to detect drift.

**Section sources**
- [gen_icons.py:1-139](file://rust/crates/front-ui/tools/gen_icons.py#L1-L139)
- [icons.rs:20-74](file://rust/crates/front-ui/src/icons.rs#L20-L74)
- [tests.rs:26-40](file://rust/crates/front-ui/src/icons/tests.rs#L26-L40)

### Custom Icon Generation
`gen_custom_icons.py` downloads custom SVG assets from GitHub, normalizes their attributes, and emits a Rust source containing:

- A catalog tag derived from the Twenty repository ref.
- `CustomIconDef` entries.
- A binary-search lookup function.
- Attribute escaping helpers.
- A `render_custom_icon` routine that handles size, color mode, stroke, and illustration wrapping.
- Named component wrappers for each custom asset.

Key normalization steps:

- Strip XML declarations and comments.
- Ensure `width`, `height`, and `data-twenty-icon` are present.
- Record original stroke width if available.
- Classify default sizes as 24 for specific assets and 20 otherwise.
- Mark illustrations separately.

```mermaid
flowchart TD
    Start(["Run gen_custom_icons.py"]) --> ListAssets["List custom SVG assets from GitHub"]
    ListAssets --> ValidateSet{"Set matches ASSETS?"}
    ValidateSet -->|No| ErrorDrift["Fail with missing or extra assets"]
    ValidateSet -->|Yes| FetchSVG["Fetch each .svg"]
    FetchSVG --> Clean["Remove XML declaration and comments"]
    Clean --> NormalizeRoot["Ensure width, height, data-twenty-icon"]
    NormalizeRoot --> Classify["Classify size, stroke support, color mode, illustration"]
    Classify --> GenerateCode["Write CustomIconDef and renderer"]
```

**Diagram sources**
- [gen_custom_icons.py:1-80](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L80)
- [gen_custom_icons.py:80-200](file://rust/crates/front-ui/tools/gen_custom_icons.py#L80-L200)
- [gen_custom_icons.py:200-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L200-L358)

**Section sources**
- [gen_custom_icons.py:1-200](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L200)
- [custom.rs:1-1113](file://rust/crates/front-ui/src/icons/custom.rs#L1-L1113)

### Verification and Drift Protection
The repository provides a check script that regenerates both generated files into a temporary directory and diffs them against committed outputs. Running this ensures the generated Rust sources remain synchronized with the upstream generator logic.

```mermaid
sequenceDiagram
    participant Dev as "Developer"
    participant Script as "check-icon-catalog.sh"
    participant Gen1 as "gen_icons.py"
    participant Gen2 as "gen_custom_icons.py"
    participant RustFmt as "rustfmt"
    participant Git as "Committed generated.rs/custom.rs"

    Dev->>Script: ./check-icon-catalog.sh
    Script->>Gen1: Generate temp generated.rs
    Script->>Gen2: Generate temp custom.rs
    Script->>RustFmt: Format generated files
    Script->>Git: Diff against committed versions
```

**Diagram sources**
- [check-icon-catalog.sh:1-12](file://rust/tools/check-icon-catalog.sh#L1-L12)

**Section sources**
- [check-icon-catalog.sh:1-12](file://rust/tools/check-icon-catalog.sh#L1-L12)

## Custom Icon Creation Process
Adding a custom icon follows a deterministic flow because the generator asserts the exact asset set.

Steps:

1. Add the SVG asset under the referenced Twenty repository path.
2. Update the `ASSETS` map in `gen_custom_icons.py` to associate the asset name with a Rust component name.
3. Place the asset into the correct category:
   - Brand/provider icons with intrinsic color should usually keep `color_mode` at `None` unless the design requires explicit color inheritance.
   - Stroke-style line art belongs in the stroke-aware set and may need the proper default size and stroke width settings.
   - Illustrations are those prefixed with `illustration-` and receive special background and color treatment.
4. Re-run the verification script so the generated Rust file updates consistently.
5. Import the generated named component into consumers instead of manually embedding SVG fragments.
6. Prefer passing size, stroke, and color through component props rather than hard-coding them inside the SVG.

For example, brand logos like Gemini, Gmail, Google, and OpenAI use fixed color schemes and are classified accordingly. Relation and data-model illustrations have distinct visual roles and are marked as illustrations.

**Section sources**
- [custom.rs:1-1113](file://rust/crates/front-ui/src/icons/custom.rs#L1-L1113)
- [gen_custom_icons.py:1-80](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L80)
- [gen_custom_icons.py:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)
- [tests.rs:180-230](file://rust/crates/front-ui/src/icons/tests.rs#L180-L230)

## Icon Sizing, Coloring, and Accessibility

### Sizing
- Generic static `Icon` defaults to size 24 when zero is passed.
- Custom icons use per-asset default sizes; brand logos typically default to 20, while some illustration-like or larger assets use 24.
- `IconStroke` provides three stroke widths mapped to numeric values: small, medium, and large.
- Static icons reuse upstream `viewBox`; custom icons rewrite root `width` and `height`.

Recommendations:
- Use the same pixel size across comparable interface elements.
- Avoid mixing stroke weights within an icon group unless intended.

**Section sources**
- [icons.rs:10-19](file://rust/crates/front-ui/src/icons.rs#L10-L19)
- [icons.rs:141-196](file://rust/crates/front-ui/src/icons.rs#L141-L196)
- [custom.rs:1-1113](file://rust/crates/front-ui/src/icons/custom.rs#L1-L1113)

### Coloring
- Static `Icon` applies color through the SVG stroke attribute; if none is provided, it falls back to `currentColor`.
- Custom icons follow a color strategy based on their `CustomIconColorMode`:
  - `None`: do not force color; preserve intrinsic fill gradients or colors.
  - `Stroke`: replace `stroke="currentColor"` with the requested color.
  - `Root`: inject or replace a `color` attribute at the root.
- Illustration icons additionally apply accent background and color tokens.

Accessibility note:
- Intrinsic brand fills should generally remain unchanged; overriding them can make logos inaccurate.

**Section sources**
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [custom.rs:200-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L200-L358)
- [custom.rs:260-358](file://rust/crates/front-ui/src/icons/custom.rs#L260-L358)

### Accessibility Attributes
- `Icon` accepts an optional `aria_label`. When provided, it sets `aria-label` and marks `aria-hidden=false` unless explicitly overridden.
- `Icon` accepts `aria_hidden` to allow hiding decorative icons.
- Static icons carry a `data-twenty-icon` attribute when marked during generation, making it possible for instrumentation or scripts to recognize Twenty-managed icons.

Best practices:
- Provide `aria_label` for meaningful actions or status icons.
- Keep `aria-hidden=true` for purely decorative graphics.
- Do not expose icons only through visual cues; pair them with visible text or accessible labels.

**Section sources**
- [icons.rs:123-196](file://rust/crates/front-ui/src/icons.rs#L123-L196)

## Performance and Bundle Size Optimization

### Tree-Shaking Considerations
- Icon data is included at compile time through generated constants.
- The resolver operates on static arrays, but the generated code still embeds every icon’s full SVG string into the binary.
- Tree-shaking cannot remove unused inner SVG content from the embedded static arrays.
- Using specific generated named components helps the bundler omit unused components, but the icon payloads in `ICON_DEFS` and `CUSTOM_ICON_DEFS` remain part of the compiled bundle.

Optimization strategies:
- Minimize the number of custom brand/illustration icons.
- Keep SVGs concise and avoid redundant duplicate glyphs.
- Prefer shared stroke-based glyphs over bespoke brand assets when semantically equivalent.
- Avoid introducing thousands of illustrative or high-fidelity brand logos without need.

### Runtime Performance
- Static resolution is O(log n) per lookup.
- Custom icon resolution is also O(log n).
- String-based HTML construction in `render_icon` avoids Leptos overhead in performance-critical contexts, but the primary Leptos component path should be used unless there is a measured bottleneck.
- Animation markers and SMIL animations exist for certain loaders; these are checked by tests and retained intentionally.

**Section sources**
- [icons.rs:37-74](file://rust/crates/front-ui/src/icons.rs#L37-L74)
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [custom.rs:200-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L200-L358)
- [tests.rs:120-140](file://rust/crates/front-ui/src/icons/tests.rs#L120-L140)

## Troubleshooting Guide

### Generator Fails with Unexpected Icon Count
If `gen_icons.py` exits with an expectation error, the Twenty reference container returned more or fewer than 4,187 icons. Verify the reference container, the Node script path, and the Twenty upstream version.

Likely causes:
- Wrong or stale reference container.
- Modified upstream icon catalog.
- Incorrect Node entry path inside the container.

**Section sources**
- [gen_icons.py:75-105](file://rust/crates/front-ui/tools/gen_icons.py#L75-L105)

### Missing Wrapper Icons
The static generator maintains a fixed list of required wrapper names. If a required Tabler icon is missing, generation fails before writing output.

Remediation:
- Add the missing Tabler glyph to the upstream catalog.
- Or temporarily disable the feature depending on business impact.
- Never expand `WRAPPER_NAMES` arbitrarily without verifying upstream availability.

**Section sources**
- [gen_icons.py:1-27](file://rust/crates/front-ui/tools/gen_icons.py#L1-L27)
- [gen_icons.py:100-139](file://rust/crates/front-ui/tools/gen_icons.py#L100-L139)

### Custom Asset Set Drift
If `gen_custom_icons.py` reports missing or extra custom assets, the list of expected SVG files no longer matches the GitHub source.

Fixes:
- Update the `ASSETS` mapping in the generator to match the real filesystem listing.
- Confirm the intended ref commit or branch for Twenty UI assets.
- Re-run `check-icon-catalog.sh` after changing assets.

**Section sources**
- [gen_custom_icons.py:110-160](file://rust/crates/front-ui/tools/gen_custom_icons.py#L110-L160)

### Icon Lookup Returns None
If `icon_def` does not resolve the expected glyph:

1. Check whether the name should be the Tabler kebab form or the Pascal form such as `IconBuildingSkyscraper`.
2. Use `icon_defs()` or tests to verify the generated catalog contains the expected entry.
3. Confirm fixture names under `fixtures/icons` correspond to existing symbols.
4. Ensure no accidental whitespace or punctuation was introduced in the name.

**Section sources**
- [icons.rs:37-74](file://rust/crates/front-ui/src/icons.rs#L37-L74)
- [tests.rs:40-87](file://rust/crates/front-ui/src/icons/tests.rs#L40-L87)

### Rendered SVG Looks Incorrect
Check the following:

- For static icons: the generated inner SVG should exclude the invisible `M0 0h24v24H0z` background square in optimized forms.
- For custom icons: verify the color mode and illustration settings; illustrations receive extra wrapper styles.
- For custom stroke icons: ensure `supports_stroke` is accurate and the original stroke width is known.

**Section sources**
- [tests.rs:89-140](file://rust/crates/front-ui/src/icons/tests.rs#L89-L140)
- [custom.rs:200-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L200-L358)

### Brand Assets Not Bundled
The Nudge brand icon generator under `rust/tools/generate-nudge-icons.py` is unrelated to the Twenty icon set. It renders brand pixels, converts them to PNGs, and creates an ICO file for favicons.

Re-generate brand assets by calling the tool with desired output and sizes.

**Section sources**
- [generate-nudge-icons.py:1-108](file://rust/tools/generate-nudge-icons.py#L1-L108)

## Conclusion
The icon system separates design-time concerns from runtime behavior:

- Design metadata is declared in TypeScript.
- Static icon glyphs are generated from a branded Twenty React icon bundle.
- Custom brand and illustration icons are fetched from a controlled GitHub asset set.
- Generated Rust code embeds complete SVG payloads into static arrays.
- The runtime provides a fast binary-search resolver, consistent sizing, stroke, coloring, and accessibility APIs.

For maintainability:

- Treat `TwentyIconDictionary.ts` as the authoritative conceptual index.
- Regenerate and diff Rust icon artifacts through the repository script.
- Validate new icons with the existing tests.
- Optimize bundle size by limiting unnecessary custom or branded assets.
- Keep accessibility attributes explicit, especially for action-oriented icons.

## Appendices

### Common Usage Patterns

#### Adding a New Static Tabler-Based Icon
1. Verify the Tabler name exists in the generated catalog.
2. Use `Icon` with the Tabler name or generate a wrapper if the icon will be frequently used.
3. Provide size, stroke, and color only if different from defaults.
4. Add `aria_label` when the icon conveys information.

Relevant paths:
- [icons.rs:76-140](file://rust/crates/front-ui/src/icons.rs#L76-L140)
- [gen_icons.py:100-139](file://rust/crates/front-ui/tools/gen_icons.py#L100-L139)

#### Adding a New Custom Brand or Illustration
1. Add the SVG asset to the targeted Twenty repository location.
2. Extend `ASSETS` in `gen_custom_icons.py`.
3. Configure color mode and default size accurately.
4. Regenerate and confirm checksums pass with the repository script.
5. Import the generated named component in Rust code.

Relevant paths:
- [gen_custom_icons.py:1-80](file://rust/crates/front-ui/tools/gen_custom_icons.py#L1-L80)
- [gen_custom_icons.py:100-358](file://rust/crates/front-ui/tools/gen_custom_icons.py#L100-L358)

#### Creating Reusable Icon Groups
Prefer creating small domain-specific wrapper components around `Icon` or the relevant custom icon component. Example patterns:

- Domain button icons: buttons that always render a specific icon alongside label text.
- Object icons: map entities such as person or company to icons via `OBJECT_ICONS`.
- Status icons: consistent size, stroke, and color tokens for success, warning, and error states.

Relevant paths:
- [icons.rs:74-97](file://rust/crates/front-ui/src/icons.rs#L74-L97)
- [icons.rs:123-196](file://rust/crates/front-ui/src/icons.rs#L123-L196)
- [tests.rs:98-118](file://rust/crates/front-ui/src/icons/tests.rs#L98-L118)