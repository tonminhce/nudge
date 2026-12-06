# Dashboards Parity & Benchmarks

<cite>
**Referenced Files in This Document**
- [seed-dashboards-fixture.py](file://rust/tools/seed-dashboards-fixture.py)
- [capture-dashboards.mjs](file://rust/tools/capture-dashboards.mjs)
- [dashboards-nudge-rebuild-summary-2026-12-01.json](file://rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json)
- [workspace-switcher-diff-after.json](file://rust/parity/drawer/workspace-switcher-diff-after.json)
- [leaf-diff.json](file://rust/parity/settings/leaf/leaf-diff.json)
- [capture-settings-leaf.mjs](file://rust/tools/capture-settings-leaf.mjs)
- [diff-settings-leaf.mjs](file://rust/tools/diff-settings-leaf.mjs)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [nudge-people.json](file://rust/parity/people-index/nudge-people.json)
- [reference-people.json](file://rust/parity/people-index/reference-people.json)
- [nudge-companies.json](file://rust/parity/people-index/nudge-companies.json)
- [reference-companies.json](file://rust/parity/people-index/reference-companies.json)
- [nudge-people-show.json](file://rust/parity/record-show/nudge-people-show.json)
- [reference-people-show.json](file://rust/parity/record-show/reference-people-show.json)
- [reference-people-show-net.json](file://rust/parity/record-show/reference-people-show-net.json)
- [reference-people-show-net-wire.json](file://rust/parity/record-show/reference-people-show-net-wire.json)
- [nudge-companies-show.json](file://rust/parity/record-show/nudge-companies-show.json)
- [reference-companies-show.json](file://rust/parity/record-show/reference-companies-show.json)
- [capture-record-index.mjs](file://rust/tools/capture-record-index.mjs)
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

The Nudge parity tooling under `rust/` exists to prove that a Rust/WebAssembly port of the Twenty CRM 2.61.0 frontend behaves and renders identically to the upstream reference. Two families of artefacts are documented here:

- **Dashboards fixtures** — a Python seed script plus a Node CDP capture harness produce database state, then measure DOM shape, computed geometry and rendered CSS so they can be compared against the Twenty 2.61.0 reference. The canonical evidence is committed under `rust/parity/dashboards/`, with a rebuild verification summary proving that re-seeding produces byte-equivalent measurements after the parity Postgres cluster was destroyed and rebuilt.
- **Parity artefacts and residuals** — workspace switcher diffs (drawer parity), settings leaf comparisons (node-pair verdicts), people/companies index captures (`rust/parity/people-index/{nudge,reference}-{people,companies}.json`) and page-view captures covering record show for both objects (`rust/parity/record-show/{nudge,reference}-people{-show,-net(-wire)}.json`, `nudge-companies-show.json`, `reference-companies-show.json`), plus the animation residual close-out recorded in `rust/UI_PARITY.md`. These records document which differences remain between Nudge and Twenty, how each was verified, and which open tasks remain before the port can be declared fully par.

Every fixture in this family follows the same contract: the parity database is recreated from source rather than copied, so a downstream engineer can re-run the seed and capture tools against an identical environment and obtain matching numbers.

## Project Structure

The dashboards parity surface spans four cooperating files:

| File | Role |
| --- | --- |
| `rust/tools/seed-dashboards-fixture.py` | Connects to PostgreSQL, resolves live metadata ids, and inserts page layout rows plus dashboard rows into the workspace schema |
| `rust/tools/capture-dashboards.mjs` | Launches Chrome over CDP, signs in via cookies/storage, navigates the dashboard routes and emits a JSON node tree with measured box geometry and computed styles |
| `rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json` | The committed comparison result: show vs empty route node counts, titles, grid style samples and screenshots |
| `rust/UI_PARITY.md` | Long-form audit recording the reproduction story, the open tasks for chart data / widget creation / layout provisioning / drawer target, and the rebuilt-environment recheck |

A parallel pair of files under `rust/tools/` and `rust/parity/settings/leaf/` supports the settings leaf parity workflow:

| File | Role |
| --- | --- |
| `rust/tools/capture-settings-leaf.mjs` | Spawns Chrome for Testing, selects the settings container by `maxWidth` heuristics and emits `leafModel`, `outline`, `headerBand`, `topBars` and `cssVars` |
| `rust/tools/diff-settings-leaf.mjs` | Joins reference vs nudge nodes on a composite key, computes per-node style deltas and geometry deltas, and writes both `leaf-diff.json` and `leaf-diff.md` |

The drawer workspace switcher artifact lives under `rust/parity/drawer/workspace-switcher-diff-after.json` and contains the structured-vs-style-vs-size breakdown of what differs between reference and nudge across the chip + popover surfaces.

Two further capture surfaces extend the parity scope beyond dashboards:

| File | Role |
| --- | --- |
| `rust/tools/capture-record-index.mjs` | Headless CDP capture driver for the people/companies index pages; driven by `INDEX_TARGET`, `INDEX_ORIGIN`, `INDEX_OUT`, `INDEX_ROUTE`, `INDEX_OBJECT`, `INDEX_THEME` / `INDEX_MEDIA`, `INDEX_W` / `INDEX_H` and `INDEX_TOKEN_FILE` |
| `rust/parity/people-index/{nudge,reference}-{people,companies}.json` | Two-sided DOM-shape fixtures asserting `gridShell`, body colours, theme, viewport and `gridVersion = "index"` for the `/objects/people` and `/objects/companies` routes |

Alongside the index captures, the record-show surface provides focused panel probes for both objects:

| File | Role |
| --- | --- |
| `rust/parity/record-show/nudge-people-show.json` | Nudge side-panel probe for the people record, asserting `.record-side-panel-shell.routed-record-side-panel-shell` |
| `rust/parity/record-show/reference-people-show.json` | Reference side-panel probe for the person record, asserting `.sobflnn` wrapper with avatar, name, `/object/person/…` info row, expand/close buttons and `data-side-panel-page-surface` |
| `rust/parity/record-show/reference-people-show-net.json` | Net-side copy of the reference panel probe (same payload as `reference-people-show.json`) |
| `rust/parity/record-show/reference-people-show-net-wire.json` | Network wire log of the reference show request, capturing the GET assets plus `POST /metadata` call |
| `rust/parity/record-show/nudge-companies-show.json` | Nudge side-panel probe for the company record, asserting `.record-side-panel-shell.routed-record-side-panel-shell` |
| `rust/parity/record-show/reference-companies-show.json` | Reference side-panel probe for the company record, asserting `.sobflnn` wrapper with square avatar "I" and `/object/company/…` info row |

```mermaid
graph TB
    subgraph "Seeding"
        Seed["seed-dashboards-fixture.py"]
        PSQL["PostgreSQL 127.0.0.1:5444"]
    end

    subgraph "Capture"
        Cap["capture-dashboards.mjs"]
        CapIndex["capture-record-index.mjs"]
        Chrome["Chrome over CDP"]
        Server["nudge server :3130"]
    end

    subgraph "Artefacts"
        Summary["dashboards-nudge-rebuild-summary-2026-12-01.json"]
        UIParity["UI_PARITY.md"]
        Drawer["workspace-switcher-diff-after.json"]
        LeafDiff["settings/leaf/leaf-diff.json"]
        IndexCaptures["people-index/*.json"]
        ShowCaptures["record-show/*.json"]
    end

    Seed --> PSQL
    Cap --> Chrome
    CapIndex --> Chrome
    Chrome --> Server
    Server --> PSQL
    Cap --> Summary
    CapIndex --> IndexCaptures
    Seed --> Summary
    Summary --> UIParity
    LeafDiff --> UIParity
    Drawer --> UIParity
    IndexCaptures --> ShowCaptures
    ShowCaptures --> UIParity
```

**Diagram sources**
- [seed-dashboards-fixture.py:28-192](file://rust/tools/seed-dashboards-fixture.py#L28-L192)
- [capture-dashboards.mjs:1-282](file://rust/tools/capture-dashboards.mjs#L1-L282)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [dashboards-nudge-rebuild-summary-2026-12-01.json:1-200](file://rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json#L1-L200)

**Section sources**
- [seed-dashboards-fixture.py:1-192](file://rust/tools/seed-dashboards-fixture.py#L1-L192)
- [capture-dashboards.mjs:1-282](file://rust/tools/capture-dashboards.mjs#L1-L282)
- [dashboards-nudge-rebuild-summary-2026-12-01.json:1-200](file://rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json#L1-L200)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [UI_PARITY.md:4130-4201](file://rust/UI_PARITY.md#L4130-L4201)

## Core Components

### Dashboards fixture seed script

`seed-dashboards-fixture.py` is the deterministic entry point for the dashboards parity lane. It takes a database name and an optional `--empty-only` flag, connects to PostgreSQL at `127.0.0.1:5444` via the homebrew PostgreSQL 17 client, and issues raw SQL inserts. Its design deliberately avoids copying metadata ids from the upstream database: instead it queries `core.workspace`, `information_schema.schemata`, `core.application` (`name = 'Standard'`) and `core."objectMetadata"` (`"namePlural" = 'opportunities'`) at runtime. Because these references resolve against the live target database, the fixture survives a full rebuild — this is precisely the behaviour confirmed by the rebuild summary artefact.

The script reads the captured wire layout from `parity/dashboards/port-layout-2026-12-01.json` (or `rust/parity/dashboards/port-layout-2026-12-01.json`) and materialises:

- one `core.pageLayout` row with id `7a7a0000-0000-4000-8000-000000000001` and type `DASHBOARD`;
- one `core.pageLayoutTab` row with id `7a7a0000-0000-4000-8000-000000000011`, position 0, layout mode `GRID`, active;
- one `core.pageLayoutWidget` row per widget found in the tab, typed as `GRAPH` when the source indicates a graph, otherwise `null` for the object link;
- one `dashboard` row in the resolved workspace schema with id `7a7a0000-0000-4000-8000-000000000021` titled "Parity Board".

It then always appends the empty-layout surface: `pageLayout` id `7a7a0000-0000-4000-8000-000000000031`, tab `7a7a0000-0000-4000-8000-000000000032` ("Tab 1"), and dashboard id `7a7a0000-0000-4000-8000-000000000041` titled "Empty Parity Board". The empty surface is required because the first-widget placeholder is only reachable through an empty tab.

Two details make the script robust against injected content: the `dollar_quote` helper wraps JSON literals in `"$tag$…$tag$"` delimiters and raises if the content collides with the tag, and `sql_text` escapes single quotes by doubling them. All inserts use `ON CONFLICT (id) DO NOTHING` so repeated runs are idempotent. After seeding, it prints the two routes the capture tool must visit: `/object/dashboard/7a7a0000-0000-4000-8000-000000000021` and `/object/dashboard/7a7a0000-0000-4000-8000-000000000041`.

Note the behavioural gap the script works around: the `createDashboard` mutation provisions no page layout, so the seeded rows exist even though product-created dashboards cannot reach the same state — flagged as open task 3 in `UI_PARITY.md`.

```mermaid
flowchart TD
    Start(["python3 seed-dashboards-fixture.py <database>"]) --> ParseArgs["Parse args<br/>extract --empty-only"]
    ParseArgs --> ResolveIds["psql: workspace id, schema, application id,<br/>opportunities objectMetadataId"]
    ResolveIds --> Valid{"All ids present?"}
    Valid -->|No| Fail["Exit: workspace/schema/application not found"]
    Valid -->|Yes| ReadFixture["Read port-layout-2026-12-01.json"]
    ReadFixture --> InsertLayout["INSERT pageLayout DASHBOARD"]
    InsertLayout --> InsertTab["INSERT pageLayoutTab GRID position 0"]
    InsertTab --> LoopWidgets["For each widget: INSERT pageLayoutWidget<br/>type GRAPH -> objectMetadataId"]
    LoopWidgets --> InsertDashboard["INSERT workspace.dashboard<br/>title Parity Board"]
    InsertDashboard --> InsertEmptyLayout["INSERT empty pageLayout + tab"]
    InsertEmptyLayout --> InsertEmptyDashboard["INSERT workspace.dashboard<br/>title Empty Parity Board"]
    InsertEmptyDashboard --> PrintRoutes["Print capture routes"]
    PrintRoutes --> End([Done])
    Fail --> End
```

**Diagram sources**
- [seed-dashboards-fixture.py:50-192](file://rust/tools/seed-dashboards-fixture.py#L50-L192)

**Section sources**
- [seed-dashboards-fixture.py:1-192](file://rust/tools/seed-dashboards-fixture.py#L1-L192)

### Capture harness

`capture-dashboards.mjs` is the browser-facing half of the fixture. It loads credentials from `PARITY_CREDS` (default `/tmp/nudge-ref-creds.json`) and optionally overrides them from `PARITY_TOKEN` (default `/tmp/ref-token-creds.json`), requiring an `origin` either inside the credential file or set via `PARITY_ORIGIN`. Routes default to `/dashboards` via `PARITY_ROUTES` and output goes to `PARITY_OUT` (default `parity/dashboards`), with the date suffix controlled by `PARITY_SUFFIX`.

The harness defines a fixed `STYLE_KEYS` list (roughly 70 computed-style properties including `gridTemplateColumns`, `gridAutoRows`, `columnGap`, `borderRadius`, `boxShadow`, `fontFamily`, `fontSize`, `fontWeight`, `cursor`, `userSelect`, and the inset/margin/padding shorthands) and serializes every node below the root selector with a depth-limited DOM path, cleaned text, ARIA/title/role attributes, and a `getBoundingClientRect()` box. SVG and IMG nodes carry extra `svgSize`/`svgStroke`/`src`/`alt` probes.

Interactive element probing collects up to 160 focusable elements with their tag, visible rect and attributes. Per-node matched CSS rules are also collected by iterating `document.styleSheets` and testing `matches()` against each rule selector. Network requests filtered by `graphql|metadata|rest|dashboard` are accumulated so the operator can see which API calls the route exercised.

Navigation is conditional on `PARITY_MODE`: `nudge` waits for `.workspace-shell` and guards off `/welcome`, while `reference` looks for the legacy shell selectors (`nav`, `aside`, `[class*="sidebar"]`). Once signed in — cookies plus `storage` entries `nudge.token`, `nudge.workspaceId` and optionally `nude.theme` — the harness visits each configured route and waits for `ready=true` before walking the tree.

```mermaid
sequenceDiagram
    participant Harness as "capture-dashboards.mjs"
    participant CDP as "Chrome CDP :9361"
    participant Auth as "nudge auth cookie"
    participant Route as "Dashboard route"
    participant Output as "parity/dashboards/*.json"

    Harness->>Harness: read PARITY_CREDS / PARITY_TOKEN
    Harness->>CDP: launch headless Chrome
    CDP-->>Harness: connected
    Harness->>Auth: inject accessToken + refreshToken cookies
    Harness->>Auth: persist nudge.token / nudge.workspaceId
    Harness->>Route: goto origin/welcome
    Route-->>Harness: ready=true
    Harness->>Route: navigate configured routes
    Route-->>Harness: DOM mounted
    Harness->>Route: execute walker script
    Route-->>Harness: node tree with box/style/CSS matches
    Harness->>Output: write comparison summary
```

**Diagram sources**
- [capture-dashboards.mjs:1-200](file://rust/tools/capture-dashboards.mjs#L1-L200)

**Section sources**
- [capture-dashboards.mjs:1-200](file://rust/tools/capture-dashboards.mjs#L1-L200)

### Index and record-show capture fixtures

The `rust/parity/people-index/` directory holds four two-sided DOM-shape snapshots for the two built-in index pages. Each capture carries a small shared header — `target` (`nudge` or `reference`), `side` (`people` or `companies`), `origin`, `route`, `capturedAt`, `themeAttr`/`theme`/`media` (all `light`), a `viewport` of `1440 × 900` at `dpr` 2, `bodyBackground`, `bodyColor`, `headSticky` (positioned sticky at `zIndex: 10`) and `gridVersion = "index"` — followed by a `nodes.gridShell` anchor describing the table header surface.

| Capture | Side | Route | Anchor class | Notable shell difference |
| --- | --- | --- | --- | --- |
| `nudge-people.json` | nudge | `/objects/people` | `.record-table` | `role = "table"`, `aria = "Records"`, `width 1340px`, height `130px` |
| `reference-people.json` | reference | `/objects/people` | `.s16b0281` | `role = null`, `aria = null`, `width 1340px`, height `130px`, flex direction column |
| `nudge-companies.json` | nudge | `/objects/companies` | `.record-table` | `role = "table"`, `aria = "Records"`, width `1219px`, height `163px` |
| `reference-companies.json` | reference | `/objects/companies` | `.s16b0281` | `role = null`, `aria = null`, width `1218px`, height `163px`, flex direction column |

Both sides agree on `bodyColor` (`color(display-p3 0.2 0.2 0.2)`), `headSticky` positioning, and viewport, while `bodyBackground` differs slightly between the local server (`rgb(252,252,252)`) and the remote reference (`color(display-p3 0.945 0.945 0.945)`). The shell classes diverge completely: Nudge uses the semantic `.record-table` surface whereas the reference applies its scoped utility class `.s16b0281`. These files are comparable pairs but are committed as raw payloads rather than diff reports; any automated comparison must pair `nudge-people.json` with `reference-people.json` and `nudge-companies.json` with `reference-companies.json` first.

The record-show surface consists of focused panel probes for each object. `nudge-people-show.json` and `nudge-companies-show.json` assert `.record-side-panel-shell routed-record-side-panel-shell` at their `href`, confirming the routed `RecordSidePanel` frame was reached. Their counterpart `reference-people-show.json` and `reference-companies-show.json` assert the `.sobflnn` wrapper present in the reference implementation, carrying the avatar, name heading, `data-side-panel-page-info` row showing `/object/person/<id>` or `/object/company/<id>`, the expand/close affordance buttons, and `data-side-panel-page-surface="side-panel"`.

`reference-people-show-net.json` is the net-side copy of the reference panel probe, and `reference-people-show-net-wire.json` extends it with a network wire log. The wire log begins with the standard asset prefetch chain (`metadataStoreState`, `graphql`, `metadata-label-placeholder`, the various `graphql-*` utilities) followed by `POST /metadata`, and records the page's FindOnePerson response alongside the full HTML snapshot. This pairing means an operator can confirm the referenced record payload was present before inspecting the rendered panel structure.

`capture-record-index.mjs` drives both index captures. It accepts `INDEX_TARGET` (`reference` or `nudge`), `INDEX_ORIGIN`, `INDEX_OUT`, `INDEX_ROUTE` (default `/objects/people`), `INDEX_OBJECT` (default `people`), `INDEX_THEME` / `INDEX_MEDIA` (default `light`), `INDEX_W` / `INDEX_H` (default `1440` / `900`) and `INDEX_TOKEN_FILE`. When `TARGET=nudge` it requires `INDEX_TOKEN_FILE`; otherwise it treats the destination as public. The driver opens a session through `./ui-parity-cdp.mjs`, navigates the configured route, and writes the resulting node snapshot to `INDEX_OUT`. It intentionally does not depend on the legacy `rust/tools/_rvd-outline.mjs` or `rust/tools/_rvd-probe.mjs` helpers, which were removed during the rebase — the current driver owns all CDP setup, wait predicates and output logic directly.

**Section sources**
- [nudge-people.json:1-80](file://rust/parity/people-index/nudge-people.json#L1-L80)
- [reference-people.json:1-60](file://rust/parity/people-index/reference-people.json#L1-L60)
- [nudge-companies.json:1-40](file://rust/parity/people-index/nudge-companies.json#L1-L40)
- [reference-companies.json:1-40](file://rust/parity/people-index/reference-companies.json#L1-L40)
- [nudge-people-show.json:1-8](file://rust/parity/record-show/nudge-people-show.json#L1-L8)
- [reference-people-show.json:1-8](file://rust/parity/record-show/reference-people-show.json#L1-L8)
- [reference-people-show-net.json:1-8](file://rust/parity/record-show/reference-people-show-net.json#L1-L8)
- [reference-people-show-net-wire.json:1-40](file://rust/parity/record-show/reference-people-show-net-wire.json#L1-L40)
- [nudge-companies-show.json:1-8](file://rust/parity/record-show/nudge-companies-show.json#L1-L8)
- [reference-companies-show.json:1-8](file://rust/parity/record-show/reference-companies-show.json#L1-L8)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)

### Committed rebuild summary artefact

`rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json` is the machine-checked certificate that the fixture and harness reproduce consistently. Its top-level fields tell the whole story of a reproducible lane:

- `comparison.show` and `comparison.empty` each carry a `nodes` array holding the node count for reference and nudge side by side, plus per-element-type `counts` (`gridItems`, `cards`, `headers`, `charts`, `iframes`, `placeholders`, `emptyStateNodes`), a `styleDiff` array, and `titlesEqual`.
- `capturedAt` records the exact timestamp.
- `environment` documents the exact rebuilt parity Postgres (`127.0.0.1:5444, database nudge_dash4`) and the lane server bound to `:3130`.
- `workspaceIdSource` states the workspace was minted at runtime via `POST /auth/sign-up` and persisted to `/tmp/nudge-dash4-creds.json` — no hard-coded id.
- `theme` (`light`) and `viewport` (`1440×900`) pin the measurement frame.
- `fixtureTool` and `captureTool` record which tools produced the snapshot.
- `note` explains that the style difference ignores a key the earlier capture tool did not collect (`undefined`), and that full DOM JSONs are omitted but regenerable.
- The `routes.show` block includes the URL, the ordered list of operations observed during navigation (`PublicWorkspaceData`, `FindAllViews`, `FindFieldsWidgetViews`, `FindTableWidgetViews`, `FindManyDashboards`, `FindOnePageLayout`), and sampled `grid`, `item`, `card`, `header` and `title` objects each carrying `box` coordinates and a representative `style` map.

The critical reading is `show.nodes` = `[241, 241]` and `empty.nodes` = `[163, 163]`, meaning the fresh re-capture is node-for-node identical to the pre-rebuild baseline, with zero `styleDiff` entries on both routes.

**Section sources**
- [dashboards-nudge-rebuild-summary-2026-12-01.json:1-200](file://rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json#L1-L200)
- [UI_PARITY.md:4130-4177](file://rust/UI_PARITY.md#L4130-L4177)

## Architecture Overview

The parity pipeline composes three layers that must all agree on version, viewport, theme and authentication state.

```mermaid
graph TB
    Dev["Developer"]
    Seed["seed-dashboards-fixture.py"]
    CapIdx["capture-record-index.mjs"]
    DB["PostgreSQL 127.0.0.1:5444<br/>workspace_* schemas"]
    Cap["capture-dashboards.mjs"]
    Chrome["Chrome for Testing (CDP)"]
    App["nudge server :3130"]
    Ref["Twenty 2.61.0 reference :3001"]
    Diff["Comparison summary JSON"]
    Audit["UI_PARITY.md open-task log"]

    Dev --> Seed
    Seed --> DB
    Dev --> CapIdx
    CapIdx --> Chrome
    Dev --> Cap
    Cap --> Chrome
    Chrome --> App
    Chrome --> Ref
    App --> DB
    Dev --> Ref
    App --> Diff
    Ref --> Diff
    Diff --> Audit
```

**Diagram sources**
- [seed-dashboards-fixture.py:28-192](file://rust/tools/seed-dashboards-fixture.py#L28-L192)
- [capture-dashboards.mjs:1-200](file://rust/tools/capture-dashboards.mjs#L1-L200)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [UI_PARITY.md:4130-4201](file://rust/UI_PARITY.md#L4130-L4201)

## Detailed Component Analysis

### Dashboard parity flow

The dashboards lane proceeds in a strict order because the capture tool depends on database state created by the seed script.

```mermaid
sequenceDiagram
    participant Operator as "Operator"
    participant Seed as "seed-dashboards-fixture.py"
    participant PG as "PostgreSQL :5444"
    participant Cap as "capture-dashboards.mjs"
    participant Browser as "Chrome CDP"
    participant Server as "nudge :3130"
    participant Summary as "rebuild-summary JSON"

    Operator->>Seed: python3 seed-dashboards-fixture.py nudge_dash4
    Seed->>PG: select workspace / schema / application / objectMetadata
    Seed->>PG: insert pageLayout, pageLayoutTab, pageLayoutWidget
    Seed->>PG: insert workspace.dashboard (Parity Board + Empty Parity Board)
    Seed-->>Operator: print capture routes
    Operator->>Cap: PARITY_MODE=nudge PARITY_COPS=... PARITY_OUT=parity/dashboards
    Cap->>Browser: launch headless Chrome
    Browser->>Server: GET /welcome
    Server-->>Browser: SPA mount, workspace shells
    Cap->>Browser: inject token cookies + storage
    Cap->>Server: GET /object/dashboard/7a7a0000-0000-4000-8000-000000000021
    Server->>PG: FindManyDashboards, FindOnePageLayout
    PG-->>Server: layouts + widgets
    Server-->>Browser: hydrated dashboard view
    Cap->>Browser: execute walker + interactive probes
    Browser-->>Cap: node tree with box, style, matched rules
    Cap->>Summary: write comparison JSON
    Operator->>Operator: compare with committed pre-rebuild baseline
```

**Diagram sources**
- [seed-dashboards-fixture.py:50-192](file://rust/tools/seed-dashboards-fixture.py#L50-L192)
- [capture-dashboards.mjs:150-282](file://rust/tools/capture-dashboards.mjs#L150-L282)
- [dashboards-nudge-rebuild-summary-2026-12-01.json:1-200](file://rust/parity/dashboards/dashboards-nudge-rebuild-summary-2026-12-01.json#L1-L200)

### Drawers workspace-switcher parity

The drawer workspace switcher artefact is a compact diff record with a fixed schema: `left`/`right` sides (`reference` / `nudge`), `leftOrigin`/`rightOrigin`, a total diff count, a `byKind` breakdown, and a `diffs` array where each entry names a path like `chip.attr.role` or `popover.style.zIndex`, its kind (`structure`, `style` or `size`), and the left/right values.

For the workspace switcher specifically, the recorded discrepancies fall into three kinds:

| Kind | Meaning |
| --- | --- |
| `structure` | Attribute or role value differs (for example `aria-haspopup`, `role`, `tabindex`, and the popover role) |
| `style` | Computed CSS property differs (`display`, `alignItems`, `width`, `minWidth`, `cursor`, `zIndex`, `position`) |
| `size` | Measured rectangle dimension differs (`rect.w`) |

The `byKind` tally (here 4 structure, 7 style, 1 size) is the signal used to prioritize fixes: structural differences usually indicate missing ARIA or intent semantics, while pure pixel drift points at CSS or layout-container sizing. The `leftOrigin`/`rightOrigin` fields are essential for reproducibility because floating-point pixels differ between device pixels ratios and zoom levels, so each side's base URL anchors the comparison.

This is the same diff schema the drawer tabs, command menu, welcome plane and icon colour audits reuse, which is why the parity directory carries a family of `-diff-*.json` artifacts.

**Section sources**
- [workspace-switcher-diff-after.json:1-86](file://rust/parity/drawer/workspace-switcher-diff-after.json#L1-L86)

### Settings leaf parity diffs and node-pair verdicts

The settings leaf pipeline has two halves that together form the verdict system.

`capture-settings-leaf.mjs` spawns Chrome for Testing through Puppeteer with a random remote-debugging port derived from the PID, refuses the production Chrome bundle (it will refuse any binary whose path contains `Google Chrome.app` without the `-testing` segment), and navigates each configured leaf route. It identifies the settings container by selecting `body *` nodes whose computed `maxWidth` is `760px` and height greater than 120px, preferring the shortest subtree among those candidates, falling back to `.settings-content` then `main` then `body`.

From that container it emits:

- `leafModel` — every visible descendant up to a configurable cap (`LEAF_MAX_NODES`, default 300), annotated with `kind` (`heading`, `label`, `input`, `button`, `link`, `status`, `text`), `cls` (up to two class tokens), `href`, `inputType`, `placeholder`, `readonly`, `aria`, bounding rect and a style map keyed by a fixed set (`fontSize`, `fontFamily`, `fontWeight`, `color`, `backgroundColor`, `padding`, `gap`, `borderRadius`, `border`, `lineHeight`, `transform`, `whiteSpace`, `textOverflow`, `overflow`, `flexShrink`, `display`, `flexDirection`, `maxWidth`, `margin`, `textAlign`, `justifyContent`, `alignItems`, `textTransform`, `letterSpacing`, `height`).
- `outline` — a depth-first traversal capped at 320 nodes and depth 14, with src/alt for images.
- `headerBand` — empty nodes above y=64 with meaningful text.
- `topBars` — visible nodes above y=64 wider than 600px and between 32–96px tall.
- `cssVars` — ten design tokens sampled from `document.documentElement`.
- `containerStyle` and `containerClass` for the matched container.

`diff-settings-leaf.mjs` performs the pairing. For every node it builds a composite key from `kind`, lowercased trimmed text, normalised href (IDs stripped to `<id>`), and input type. It then joins the reference and nudge maps on that key and for each paired node computes:

- `styleDelta` across seven visual keys (`fontSize`, `fontWeight`, `color`, `backgroundColor`, `padding`, `borderRadius`, `gap`, `textTransform`, `letterSpacing`);
- geometry deltas for `w` and `h`, plus `left` if the x offset difference exceeds 6px once the page left-edge bias is subtracted, and `y` if the absolute y difference exceeds 12px;
- lists of `missing` nodes (present in reference but absent in nudge) and `extra` nodes (present in nudge but absent in reference).

The writer produces `leaf-diff.json` (structured, one report item per route containing `leaves` counts, `container` with `delta`, `headerTopBar`, `missing`, `extra` and `deltas`) and `leaf-diff.md` (human-readable summaries grouped by route). Each delta entry therefore acts as a **node-pair verdict**: the path through the key space tells you exactly which logical element differs, and whether it is a missing element, an extra element, a styling divergence or a geometric shift. The current committed artefact covers the `settings-members` route with a container height delta of `532.5px` (reference) versus `467.5px` (nudge) and a margin delta of `0px 229.5px` versus `0px 119.5px`, showing the content column sits at different horizontal offsets even though the max width matches.

```mermaid
flowchart TD
    LoadRef["Load reference-route.json"] --> BuildRefIndex["Build index:<br/>kind::text::href::type"]
    LoadNudge["Load nudge-route.json"] --> BuildNudgeIndex["Build index:<br/>kind::text::href::type"]
    BuildRefIndex --> Join["Join indices on composite key"]
    BuildNudgeIndex --> Join
    Join --> PairLoop{"For each paired node"}
    PairLoop --> StyleDelta["Compute styleDelta over 7+ keys"]
    PairLoop --> GeoDelta["Compute w/h/left/y deltas<br/>thresholds 6px / 12px"]
    PairLoop --> Verdict["Emit verdict:<br/>missing / extra / styled"]
    Verdict --> WriteJSON["Write leaf-diff.json"]
    WriteJSON --> WriteMD["Write leaf-diff.md"]
```

**Diagram sources**
- [diff-settings-leaf.mjs:1-102](file://rust/tools/diff-settings-leaf.mjs#L1-L102)
- [capture-settings-leaf.mjs:1-204](file://rust/tools/capture-settings-leaf.mjs#L1-L204)
- [leaf-diff.json:1-60](file://rust/parity/settings/leaf/leaf-diff.json#L1-L60)

**Section sources**
- [diff-settings-leaf.mjs:1-102](file://rust/tools/diff-settings-leaf.mjs#L1-L102)
- [capture-settings-leaf.mjs:1-120](file://rust/tools/capture-settings-leaf.mjs#L1-L120)
- [leaf-diff.json:1-60](file://rust/parity/settings/leaf/leaf-diff.json#L1-L60)

### Index page two-sided captures

The `people-index` captures extend the parity surface beyond dashboards by asserting the two built-in object index pages — `People` and `Companies` — against their Twenty 2.61.0 counterparts. Both captures target `http://127.0.0.1:3145` on the nudge side and the remote reference host on the other, share a `1440 × 900` viewport at `dpr` 2, and assert the `gridShell` anchor at a consistent vertical offset of `y: 88`.

The meaningful differences between the sides are:

| Aspect | People | Companies |
| --- | --- | --- |
| Shell class | `record-table` (nudge) vs `s16b0281` (reference) | `record-table` (nudge) vs `s16b0281` (reference) |
| Accessibility | `role = "table"`, `aria = "Records"` | Same |
| Width | `1340px` (both) | `1219px` (nudge) vs `1218px` (reference) |
| Height | `130px` | `163px` |
| Flex direction | Row (nudge) vs Column (reference) | Row (nudge) vs Column (reference) |
| Header text | "NameContact's nameEmailsContact's Emails" | "NameThe company nameDomain NameThe compa" |

The most structurally significant observation is that Nudge's index renders through a dedicated `.record-table` surface with explicit `table` role and `Records` aria, while the reference embeds the same header inside its scoped utility class `.s16b0281` with no role or aria. The nudge shell also uses `display: block` and `flexDirection: row`, whereas the reference uses `display: flex` and `flexDirection: column`. Since the width matches exactly on the people page but drifts by 1 px on companies, these captures serve as a stable regression check: regressing back to the non-semantic shell would change the class, the roles, and the flex direction in a way the pair comparison flags immediately.

A practical note for anyone re-running the captures: `nudge-people-show.json` and `nudge-companies-show.json` are small 8-line probes that assert only the presence of `.record-side-panel-shell` at the object URL, while the corresponding `reference-*.json` files carry the full panel HTML (avatar, name heading, `data-side-panel-page-info` row, expand/close buttons and `data-side-panel-page-surface`). Comparing them requires filtering on the `tag`/`cls` anchor rather than doing a blind tree diff.

**Section sources**
- [nudge-people.json:1-80](file://rust/parity/people-index/nudge-people.json#L1-L80)
- [reference-people.json:1-60](file://rust/parity/people-index/reference-people.json#L1-L60)
- [nudge-companies.json:1-40](file://rust/parity/people-index/nudge-companies.json#L1-L40)
- [reference-companies.json:1-40](file://rust/parity/people-index/reference-companies.json#L1-L40)

### Record-show panel probes and net wire

The `record-show` captures assert the record page-view shell for both built-in objects. On the nudge side, `nudge-people-show.json` and `nudge-companies-show.json` confirm the routed side-panel frame mounts behind `.record-side-panel-shell.routed-record-side-panel-shell`, which maps to the `RoutedRecordSidePanelShell` wrapper described in the UI parity log for the non-routed `RecordSidePanel` component. On the reference side, `reference-people-show.json` and `reference-companies-show.json` assert the `.sobflnn` wrapper used by the reference implementation, which exposes the avatar, name heading, the `/object/person/<id>` or `/object/company/<id>` info row, the expand/close button pair and `data-side-panel-page-surface="side-panel"`.

| Capture | Object | Anchor | Page content |
| --- | --- | --- | --- |
| `nudge-people-show.json` | Person | `.record-side-panel-shell.routed-record-side-panel-shell` | Routed frame reached at the people UUID |
| `reference-people-show.json` | Person | `.sobflnn` | Avatar "B", name "Bob Diaz", `/object/person/bc41a498-...` |
| `nudge-companies-show.json` | Company | `.record-side-panel-shell.routed-record-side-panel-shell` | Routed frame reached at the company UUID |
| `reference-companies-show.json` | Company | `.sobflnn` | Square avatar "I", name "Initech", `/object/company/5ce57075-...` |

`reference-people-show-net.json` duplicates the panel HTML and metadata of `reference-people-show.json` and is intended as the net-side counterpart for automated pairing. `reference-people-show-net-wire.json` extends the pair with the request sequence that produced it: the initial JS bundle prefetches (`metadataStoreState`, `graphql`, `metadata-label-placeholder` and the `graphql-*` utilities), the `POST /metadata` call, and the FindOnePerson response that backs the rendered panel. This ordering matters for the audit trail recorded in `UI_PARITY.md`, where the reference show-page empty panel degradation is attributed to live-state handling and the wire capture documents that the referenced record payload itself was complete.

The pairing strategy is deliberate: operators compare `reference-people-show.json` against `reference-people-show-net.json` to confirm the HTML snapshot is intact, then cross-reference the wire log to confirm the underlying record was populated before investigating a panel rendering discrepancy.

**Section sources**
- [nudge-people-show.json:1-8](file://rust/parity/record-show/nudge-people-show.json#L1-L8)
- [reference-people-show.json:1-8](file://rust/parity/record-show/reference-people-show.json#L1-L8)
- [reference-people-show-net.json:1-8](file://rust/parity/record-show/reference-people-show-net.json#L1-L8)
- [reference-people-show-net-wire.json:1-40](file://rust/parity/record-show/reference-people-show-net-wire.json#L1-L40)
- [nudge-companies-show.json:1-8](file://rust/parity/record-show/nudge-companies-show.json#L1-L8)
- [reference-companies-show.json:1-8](file://rust/parity/record-show/reference-companies-show.json#L1-L8)

### Animation-residual close-out recorded in UI_PARITY.md

The `Live motion-token residual close-out` section (dated 2026-12-01, animation-residuals lane) documents the final sweep of the motion-token worklist. The table records for each residual the owning file and line, the port-before state, the port-after state, the reference value taken from `parity/ui/animations-reference-2026-12-01.json`, and a status. Residuals closed on this run include:

| Residual | File | Port before | Port after | Reference | Status |
| --- | --- | --- | --- | --- | --- |
| cell background transition | `parity-cells.css:110` | no cell transition | `background-color 0.12s ease-out` | `.seaqonp { background-color 0.12s ease-out }` | closed (measured on people/row-hover/side-panel/command-menu) |
| drawer header button | `drawer-tabs.css:179` | `background 0.15s ease` | `background 0.1s ease` | header-button probe `background 0.1s ease` | closed |
| drawer section action | `drawer-tabs.css:240` | `background 0.15s ease` | `background 0.1s ease` | same Button probe | closed |
| drawer tab label | `drawer-tabs.css:79` | `width 0.3s ease-in-out` | (no transition; element no longer in the scan) | reference animates `background, color, gap .15/.15/.3 ease`; label has no width transition | closed — `width: 0 → auto` is not interpolable |
| row drag-handle icon | `icon-states.css` | no styling for `.cell-drag` | `opacity 0.1s ease` (+ hover reveal) | `div.icon.s19ruk3m { opacity 0.1s ease }` | closed |
| empty-state parallax | `empty-states.css:38` | `transform 0.3s ease-out` | (transition removed) | reference shows only `emptyStateFadeIn fast ease`; no transform transition | closed at source and bundle |
| command-menu slide | `style.css:605` | `transform 0.3s cubic-bezier(0.42, 0, 0.58, 1)` | `transform 0.3s ease` | side panel `sobflnn { width 0.3s ease }`; bezier appears nowhere upstream | closed; pinned `transition: transform calc(var(--t-animation-duration-normal) * 1s)` plus negative assertion |

Everything else was marked "recorded, no change" because there is no live reference to align to — notably `style.css:419` `.merge-progress-spinner` (no merge dialog exists on any captured reference surface) and `style.css:592` `.side-panel-resizer` (reference scan finds no resize handle). The gate requirements call out formatter cleanliness, compiler warnings, and three tests: `animation_rules_use_twenty_duration_tokens_and_component_values`, `drawer_tab_strip_carries_the_reference_switcher_tokens` and `reduced_motion_rules_remove_the_matching_component_transitions`.

**Section sources**
- [UI_PARITY.md:4178-4345](file://rust/UI_PARITY.md#L4178-L4345)

## Dependency Analysis

The parity suite has a small but important dependency web.

```mermaid
graph LR
    Seed["seed-dashboards-fixture.py"] -->|executes psql| PG["PostgreSQL :5444"]
    Seed -->|reads| Wire["port-layout-2026-12-01.json"]
    Cap["capture-dashboards.mjs"] -->|CDP connect| Chrome["Chrome for Testing"]
    Cap -->|reads| Creds["PARITY_CREDS"]
    Cap -->|reads| Token["PARITY_TOKEN"]
    Chrome -->|HTTP| Server["nudge server :3130"]
    Server -->|queries| PG
    Cap -->|writes| Summary["dashboards-nudge-rebuild-summary-*.json"]
    CapIdx["capture-record-index.mjs"] -->|openSession| Chrome
    CapIdx -->|writes| IndexC["people-index/*.json"]
    CapsLeaf["capture-settings-leaf.mjs"] -->|spawns| Chrome2["Chrome for Testing"]
    CapsLeaf -->|writes| LeafC["nudge-settings*.json"]
    CapsLeaf -->|writes| LeafR["reference-settings*.json"]
    Diff["diff-settings-leaf.mjs"] -->|reads| LeafR
    Diff -->|reads| LeafC
    Diff -->|writes| LeafDiff["leaf-diff.json + leaf-diff.md"]
    Summary --> Audit["UI_PARITY.md"]
    LeafDiff --> Audit
    IndexC --> Show["record-show/*.json"]
    Show --> Audit
```

**Diagram sources**
- [seed-dashboards-fixture.py:28-192](file://rust/tools/seed-dashboards-fixture.py#L28-L192)
- [capture-dashboards.mjs:1-200](file://rust/tools/capture-dashboards.mjs#L1-L200)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [capture-settings-leaf.mjs:1-120](file://rust/tools/capture-settings-leaf.mjs#L1-L120)
- [diff-settings-leaf.mjs:1-102](file://rust/tools/diff-settings-leaf.mjs#L1-L102)

Key coupling observations:

- The seed script is **stateless with respect to upstream ids**. It does not copy metadata identifiers; it resolves them at runtime from the target database. This is the single most important design decision for reproducibility and the reason the rebuild summary passes unchanged.
- Both capture scripts are **configuration-driven**: `PARITY_MODE`, `PARITY_CREDS`, `PARITY_TOKEN`, `PARITY_ORIGIN`, `PARITY_OUT`, `PARITY_SUFFIX`, `PARITY_ROOT`, `PARITY_WIDTH`, `PARITY_HEIGHT`, `PARITY_CDP_PORT` for the dashboards harness, and `INDEX_TARGET`, `INDEX_ORIGIN`, `INDEX_OUT`, `INDEX_ROUTE`, `INDEX_OBJECT`, `INDEX_THEME`, `INDEX_MEDIA`, `INDEX_W`, `INDEX_H`, `INDEX_TOKEN_FILE` for the index harness. Changing any of these changes the measurement without touching code.
- The diff step consumes only the JSON emitted by the capture steps, so it can be re-run independently when one side's capture is regenerated.
- `UI_PARITY.md` is the **authoritative narrative** summarising every lane's outcome and open tasks; the JSON artefacts are the machine-verifiable ground truth behind it.

**Section sources**
- [seed-dashboards-fixture.py:1-192](file://rust/tools/seed-dashboards-fixture.py#L1-L192)
- [capture-dashboards.mjs:1-200](file://rust/tools/capture-dashboards.mjs#L1-L200)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [capture-settings-leaf.mjs:1-120](file://rust/tools/capture-settings-leaf.mjs#L1-L120)
- [diff-settings-leaf.mjs:1-102](file://rust/tools/diff-settings-leaf.mjs#L1-L102)

## Performance Considerations

Parity measurement latency is dominated by three factors, all explicit in the tools:

| Factor | Where controlled | Behaviour |
| --- | --- | --- |
| Page readiness | `settled('document.readyState === "complete"', ...)` and the `onApp` predicate in `capture-dashboards.mjs` | Defaults to a 45s timeout via `timeoutMs = 45000`; the animated-residuals section notes using `--settle 30000` for cold debug wasm boot |
| Navigation filter | `Network.requestWillBeSent` handler matching `graphql|metadata|rest|dashboard` and excluding static assets | Captures only API traffic relevant to route parity |
| Node budget | `LEAF_MAX_NODES` (default 300) and outline cap of 320 / depth 14 | Prevents runaway traversal on large pages such as the objects plane |

The rebuild verification in `dashboards-nudge-rebuild-summary-2026-12-01.json` demonstrates the measurement is stable: the summary was generated twice against the same rebuilt cluster (`241` nodes for show, `163` nodes for empty) with zero style differences and identical title ordering. No network request count variance is reported between the two runs.

For the leaf diff, geometry tolerances act as built-in noise rejection: a horizontal offset must exceed 6px and a vertical offset must exceed 12px before a `left`/`y` geometry delta is reported. This intentionally allows sub-pixel rendering differences (device scale factor, anti-aliasing rounding, font metrics) not to register as a failure, while still catching genuine layout shifts such as the 110px margin delta on the settings-members container.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common failure modes and their diagnostics are surfaced directly by the tools.

| Symptom | Likely cause | Resolution |
| --- | --- | --- |
| Seed exits with "workspace/schema/application not found - sign up through the server first" | Target database has no core bootstrap rows | Run the sign-up flow against the server first, so `core.workspace` and `core.application` rows exist |
| Seed fails inside `psql(...)` | `PGPASSWORD`, host or port mismatch, or missing PostgreSQL client at the hard-coded path | Ensure `/opt/homebrew/opt/postgresql@17/bin/psql` is available and `postgres` user/password are correct |
| Seed raises "fixture content collides with the dollar-quote tag" | A widget configuration JSON contains the literal delimiter `$nudgejson$` | Rename the tag in the script or escape the content |
| Capture throws "no origin in creds and PARITY_ORIGIN unset" | `PARITY_CREDS` lacks an `origin` field and the env var is empty | Provide `PARITY_ORIGIN` or add `origin` to the credentials file |
| Capture times out | SPA has not mounted within the default 45s window | Increase the settle timeout or confirm `PARITY_MODE` matches the build being tested |
| Leaf capture throws "Set CHROME_BIN to a Chrome for Testing binary" | No `CHROME_BIN` pointing at a testing Chrome bundle | Set `CHROME_BIN` to a non-production `Google Chrome for Testing` path |
| Leaf capture throws "Refusing the production Chrome bundle" | Path contains `Google Chrome.app` without the testing segment | Point at the `Google Chrome for Testing.app` bundle instead |
| Settings diff skips a route | One of `reference-<route>.json` or `nudge-<route>.json` is missing | Re-capture the missing side before re-running the diff |
| Style differences appear only on one route | Container selection heuristic picked a different node | Inspect `containerClass`/`containerStyle` in the respective captures |
| Index capture throws "INDEX_ORIGIN and INDEX_OUT are required" | Environment is missing one of the required index variables | Set `INDEX_ORIGIN` and `INDEX_OUT` |
| Index capture throws "INDEX_TARGET must be reference or nudge" | `INDEX_TARGET` is mis-set | Set to `reference` or `nudge` |
| Index capture with `INDEX_TARGET=nudge` throws | `INDEX_TOKEN_FILE` is unset | Provide `INDEX_TOKEN_FILE` pointing at the credential store |

For the dashboards lane specifically, the documented known gaps are worth checking first before investigating a regression:

1. Chart data transport — no `barChartData` query hits, so every graph renders the "No data" layer.
2. Widget creation — `page_layouts.rs` exposes only queries plus update; nothing creates or deletes a tab or widget, and the update requires every widget id to already exist.
3. Layout provisioning — `createDashboard` returns `pageLayoutId: null`, so product-created dashboards cannot reach the empty state captured above.
4. Drawer target — the command menu maps `GO_TO_DASHBOARDS` to `/dashboards`, which serves as a 404 on the reference.
5. 404 copy differs — the fallback copy and return-to-workspace wording differ from the reference.
6. Placeholder implementation — `PlaceholderType` has no `NoWidgets` variant, duplicating the two `<img>` elements instead of reusing `AnimatedPlaceholder`.
7. Edit-mode surface — widget picker, drag, resize, tab bar and remove are unported pending tasks 2 and 3.

For the newly added index and record-show captures, two additional failure modes apply:

| Symptom | Likely cause | Resolution |
| --- | --- | --- |
| Panel probe reports `found: false` | The panel did not mount at the expected URL, or the wrong `INDEX_TARGET` was used | Verify the object UUID exists and that `INDEX_TARGET` matches the side being tested |
| Reference panel HTML differs but wire log still shows 200 | Live-state degradation on the reference (panel empty despite a populated payload) | Confirm the wire log records a successful FindOnePerson; treat as reference behaviour rather than a defect |

**Section sources**
- [seed-dashboards-fixture.py:36-105](file://rust/tools/seed-dashboards-fixture.py#L36-L105)
- [capture-dashboards.mjs:1-80](file://rust/tools/capture-dashboards.mjs#L1-L80)
- [capture-record-index.mjs:1-30](file://rust/tools/capture-record-index.mjs#L1-L30)
- [capture-settings-leaf.mjs:20-40](file://rust/tools/capture-settings-leaf.mjs#L20-L40)
- [diff-settings-leaf.mjs:36-44](file://rust/tools/diff-settings-leaf.mjs#L36-L44)
- [UI_PARITY.md:4178-4201](file://rust/UI_PARITY.md#L4178-L4201)
- [reference-people-show-net-wire.json:1-40](file://rust/parity/record-show/reference-people-show-net-wire.json#L1-L40)

## Conclusion

The dashboards parity and benchmark toolchain is built around a single reproducibility principle: **never ship measured state without the recipe that produced it**. The seed script resolves all metadata identifiers from the live database rather than copying them, so a rebuilt parity cluster yields an identical fixture. The capture harness pins viewport (1440×900), theme (light), device pixel ratio and authentication state, and emits a structured node tree with computed styles and matched CSS rules rather than relying solely on screenshots. The committed rebuild summary is the machine-checked proof that this chain still holds after the underlying Postgres instance was destroyed and restored.

Together with the drawer workspace-switcher diff, the settings leaf node-pair verdicts, the new people/companies index captures, the record-show panel probes and net wire log, and the animation residual close-out recorded in `UI_PARITY.md`, these tools give the port a continuous, comparable measure of how far it is from Twenty 2.61.0 — separating genuine semantic and accessibility regressions (structural diffs) from harmless rendering drift (geometry diffs) and documenting each remaining gap with the exact reference value it must reach.

The parity surface grew in this round to cover index pages and record show alongside dashboards. `rust/parity/people-index/{nudge,reference}-{people,companies}.json` pair the people and companies tables side by side, and `rust/parity/record-show/{nudge,reference}-people{-show,-net(-wire)}.json` plus `nudge-companies-show.json`/`reference-companies-show.json` pin the record side-panel shell and its underlying wire payload. `capture-record-index.mjs` drives these captures with its own self-contained CDP session opener, no longer delegating to the `_rvd-outline.mjs` and `_rvd-probe.mjs` helpers that were removed during the rebase. Correspondingly, `rust/UI_PARITY.md` has been updated to reflect this expanded scope and to stop treating the parity directories as Nudge-only PNG artifacts.