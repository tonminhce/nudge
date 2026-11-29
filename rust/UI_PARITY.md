# UI parity

Reference: Twenty CRM `twenty/v2.61.0`. Measure both applications under the same
viewport, theme, fonts, device pixel ratio and authenticated state. Default visual
tolerance is zero; branding/text substitutions must be explicit.

## Icon and design-token audit

### Tabler catalog

- Upstream export set: 4,187 icons (`ALL_ICONS` in the 2.61.0 frontend bundle).
- Local source: `crates/front-ui/src/icons/generated.rs`.
- Generator: `crates/front-ui/tools/gen_icons.py`.
- Evidence: fresh regeneration is byte-identical before formatting; 4,186 icons have
  `data_twenty_icon: false`, and the custom `IconAddressBook` has `true`, matching
  upstream SVGR output.
- Defaults now match Tabler: size 24, stroke 2, `currentColor`; `className`, `style`
  and `aria-hidden` are forwarded.

### Custom SVG catalog

- Upstream assets: 46 SVG files under `packages/twenty-ui/src/assets/icons`.
- Local source: `crates/front-ui/src/icons/custom.rs`.
- Generator: `crates/front-ui/tools/gen_custom_icons.py`.
- Pin: commit `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0`; the generator fails if the
  upstream asset set differs from its manifest.
- Corrections in this slice:
  - custom assets are fetched from the pinned commit, not moving `main`;
  - every custom SVG receives the upstream `data-twenty-icon=""` root attribute;
  - `IconLockCustom` is separate from the Tabler `IconLock`;
  - default sizes follow `theme.icon.size` (`lg=20`, explicit 24 where upstream uses 24);
  - stroke and color behavior follows each upstream component;
  - illustrations use the upstream wrapper styles and `accent3`/`accent8` theme tokens;
  - `IconSparkle2`, `IconChartBarHorizontal` and `ThinkingOrbitLoaderIcon` match their
    upstream root attributes, defaults and animation markup.
- Unit evidence: 22 icon contract tests pass.
- Browser evidence (built-in browser, reference `:3001`, local gallery `:1420`):
  - `IconUser`, Tabler `IconLock` and custom `IconAddressBook` match the reference DOM
    after canonicalizing attribute order, whitespace and Leptos `<!---->` markers;
  - 40 custom components exported by the built reference icon chunk match local path
    geometry and computed width, height, color, fill, stroke and stroke-width exactly;
  - `IconSparkle2`, `IconChartBarHorizontal` and `ThinkingOrbitLoaderIcon` have canonical
    SVG equality with the reference; the chart wrapper's computed transform and flex
    behavior also match;
  - the five tree-shaken custom assets (`groq`, `illustration-many-to-many`,
    `illustration-one-to-one`, `lock`, `many-to-one`) are verified against the pinned
    source/raw SVG because the production bundle does not export those components.
- Status: `VERIFIED` for the icon catalog; component/page interaction parity remains open.

## Remaining UI units

### U1: production overlays and navigation

Files: `crates/front-ui/src/components/{dialog,popover,menu,tabs}.rs`,
`crates/front-ui/src/components/overlay_support.rs` and
`crates/front-app/assets/primitives.css`.

- Dialog: portal presence with 300 ms enter/exit, background inert/ARIA hiding,
  stacked Escape handling, focus entry/trap/restoration and reference-counted
  scroll locking.
- Popover: portal presence with 150 ms enter/exit, controlled/uncontrolled open,
  focus-out and outside dismissal, suppressed focus return for outside actions,
  fixed placement with flip/clamp and resize/scroll repositioning. The portal stays
  mounted while an inner `Show` controls content presence.
- Overlay stack: owner-independent `RefCell` storage plus a window change event;
  keyboard handlers read the DOM `key` property through `Reflect` so synthetic and
  native keyboard events share the same path.
- Menu: native disabled items, radio/menuitem roles, roving focus,
  arrow/Home/End/typeahead, focus-out/outside close and opener restoration.
- Tabs: controlled/uncontrolled selection, manual Enter/Space/arrow activation,
  reactive panels, `keep_mounted`, RTL/vertical indicator geometry and
  `ResizeObserver` repositioning.
- Create-dialog and view-picker now use the shared Modal and Menu primitives in
  `crates/front-app/src/record_index.rs`.
- Browser exercise covered focus trap/return, Escape/backdrop/outside dismissal,
  enter/exit opacity, post-transition unmount, inert cleanup, disabled-item
  skipping, typeahead, reactive panel switching, controlled selection veto,
  Modal-over-Popover stacking with focus restoration, and Tabs indicator updates
  after a `ResizeObserver` layout change.
  Evidence: `parity/overlays/browser-evidence.json`,
  `parity/overlays/gallery-modal.png` and `parity/overlays/popover-flip.png`.
- Remaining: authenticated side-by-side visual diff against Twenty and
  release-frame-time measurements. Do not treat the behavior exercise as a
  zero-diff certificate.

### U2: shared metadata/context substrate

Files: `crates/front-core/src/{projection,metadata_store,access_context,client_config}.rs`.

- Status: `IMPLEMENTED`. Object and field IDs plus
  `labelIdentifierFieldMetadataId` are preserved, and record ordering resolves the
  label field by metadata ID rather than assuming `name`.
- `MetadataStore::current_typed` extracts command-menu DTOs while skipping malformed
  rows. Command-menu context models the pinned page type, object/core-object,
  selection and page-layout filters.
- Settings sections map to the upstream permission vocabulary and can add an
  explicit public-feature requirement. Server enforcement remains authoritative.
- Remaining: contextual command-menu rendering and settings leaves.

### U4: record index/show

Files: `crates/front-app/src/{record_index,record_views,pages,record_order}.rs`.

- Status: `IMPLEMENTED` for metadata-derived labels, index/show fields, composite and
  relation display, search/sort, create/edit drafts and generic field editors.
- The 240-slot virtual window is unchanged; descriptor lists are computed once per
  metadata response rather than per row.
- Remaining: standard view seeding, named views/filter builder, groups, aggregates,
  drag/drop, a shared metadata cache and authenticated visual comparison. The
  browser record route currently redirects to `/welcome` without a session.

### Shell: contextual command menu and routed panel

Files: `crates/front-app/src/{command_menu,side_panel}.rs`.

- Current object/record/selection context, sections, permissions and hotkeys.
- Panel deep links, history stack, back/forward, close/Escape, focus restoration,
  resize bounds and motion.

### U5: settings leaves

File: `crates/front-app/src/pages.rs`.

Replace the seven placeholder links with Profile, Experience, Data Model,
Members/Roles, API Keys and General editors, including permission gates and real
metadata refresh behavior.

## Evidence that must not be reused

- Password/sign-in/toast ledgers are marked legacy in FEATURE-PARITY.md.
- `parity/ui/welcome-diff.json` contains 157 differences despite older prose saying 12.
- `head-command-menu-reference.json` and `head-record-show-reference.json` landed on
  `/welcome`; they do not certify those product surfaces.
- `parity/people-index/` and `parity/record-show/` contain only Nudge PNGs.
- Existing UI JSON omits candidate commit/build, fixture and authenticated state.
