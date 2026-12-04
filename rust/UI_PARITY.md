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

### Icon colour and behavioural states

Reference swept live through CDP (mouse + keyboard dispatched so Chrome applies
`:hover`/`:focus-visible`) on `ws-…localhost:3001`, cross-checked against the
upstream styled source (`Button.module.scss`, `IconButton.module.scss`,
`NavigationDrawerItem.tsx`, `focus-ring` mixin). The port baseline was swept on
`:3000` before and after injecting the edited `icon-states.css`. Evidence and the
full per-icon table: `parity/icons/icon-states-audit-2026-12-01.md`,
`parity/icons/reference-states-2026-12-01.json`,
`parity/icons/port-states-{before,after}-2026-12-01.json`.

Icon foreground does not shift on hover/active/focus for icon buttons — only the
button background and the focus outline change; object-hue icons keep their hue.

- Icon-button `:focus-visible` ring: reference 2px solid `--t-color-blue` on 19
  focusable icon buttons; the port was on the UA `1px auto` ring and now emits
  the 2px blue ring (8 → 16 ringed elements live after the change, re-captured
  against the rebuilt/seeded parity DB) —
  `icon-states.css:15,48,52`.
- `icon-states.css` now mirrors the upstream variant×colour matrix that was
  partial before: danger non-solid `:hover` corrected to `--t-background-danger`
  with `:active` `--t-color-red3` added, success non-solid `:hover`/`:active`
  (`--t-color-green3`/`--t-color-green4`) added, solid accent/danger/success
  backgrounds and hover/active ramps added, and the round-solid-accent `:disabled`
  override (`--t-font-color-tertiary` + `--t-background-quaternary`) added.
- `icons/color.rs` gained the `FONT_INVERTED` token and an
  `icon_button_foreground(variant, colour)` mapping with the `ICON_BUTTON_FOREGROUND`
  matrix, pinned by `icon_button_foreground_matches_the_state_matrix` and
  `icon_button_states_never_shift_the_glyph_foreground` so the CSS mapping cannot
  drift. The colour map is test-only (render-neutral); the only render-affecting
  edit is `icon-states.css`.
- Record-chip / object-hue mapping re-checked (`person → blue → --t-color-blue10`)
  and left consistent with the `record-chip-hue` lane.
- Open (outside owned files): drawer **utility** nav icons bake the object-hue
  token in `crates/front-app/src/layout.rs:39` (`navigation_icon`) instead of
  `currentColor`, so the reference secondary→primary nav-icon hover
  (`NavigationDrawerItem.tsx` `StyledItem:hover`) is not reproduced; the
  `.drawer-item` cascade in `crates/front-app/assets/style.css:316-318` is
  otherwise correct. Coloured-solid icon buttons force white upstream but use
  `--t-font-color-inverted` (correct in light, dark residual) and none render on
  the audited routes. Upstream gates `:hover` behind `@media (hover:hover)`; the
  port applies it unconditionally (no pointer-side difference, verified live).

## Stub routes in the port's router (2026-12-03, measured on main 9da1d6a1)

The port's `<Routes>` table declares these paths, so the SPA does not 404 on them, but each one
mounts `StubPage` (a title-only placeholder) instead of the reference's page. Counted directly from
`rust/crates/front-app/src/app.rs:284-311`; the reference's own onboarding-state→path mapping is
exercised in `packages/twenty-front/src/modules/app/hooks/__tests__/usePageChangeEffectNavigateLocation.test.ts:200-215`
and its `/workflows`, `/agents`, `/inbox`, `/chat` routes in
`packages/twenty-front/src/modules/context-store/components/__tests__/RouteContextStoreProvider.test.tsx:220-279`.

| port route | placeholder | port file:line | open task |
| --- | --- | --- | --- |
| `/verify-email` | `StubPage "Verify email"` | `rust/crates/front-app/src/app.rs:284` | port the verify-email page (form + resend + status) |
| `/reset-password/:token` | `StubPage "Reset password"` | `rust/crates/front-app/src/app.rs:285` | port the reset-password form and its token-error states |
| `/invite/:hash` | `StubPage "Join workspace"` | `rust/crates/front-app/src/app.rs:286` | port the invite join page |
| `/workspace-activation` | `StubPage "Activate workspace"` | `rust/crates/front-app/src/app.rs:287` | port the workspace-activation onboarding step |
| `/create/profile` | `StubPage "Create profile"` | `rust/crates/front-app/src/app.rs:288` | port the profile-creation onboarding step |
| `/sync/emails` | `StubPage "Sync emails"` | `rust/crates/front-app/src/app.rs:289` | port the email-sync onboarding step |
| `/invite-team` | `StubPage "Invite team"` | `rust/crates/front-app/src/app.rs:290` | port the invite-team onboarding step |
| `/book-call` | `StubPage "Book a call"` | `rust/crates/front-app/src/app.rs:291` | port the book-a-call page |
| `/plan-required` | `StubPage "Plan required"` | `rust/crates/front-app/src/app.rs:292` | port the plan-required gate |
| `/authorize` | `StubPage "Authorize"` | `rust/crates/front-app/src/app.rs:293` | port the OAuth consent screen (pairs with the `/auth/apps/authorize` server row) |
| `/getting-started` | `StubPage "Getting started"` | `rust/crates/front-app/src/app.rs:302` | port the guided setup page |
| `/workflows` | `StubPage "Workflows"` | `rust/crates/front-app/src/app.rs:303` | port the workflow list page (cards, filters, create) |
| `/workflow/:id` | `StubPage "Workflow"` | `rust/crates/front-app/src/app.rs:304` | port the workflow editor (step canvas, 23 action types, 4 trigger kinds, Handlebars variable picker) |
| `/agents` | `StubPage "Agents"` | `rust/crates/front-app/src/app.rs:305` | port the agents list page |
| `/agent/:id` | `StubPage "Agent"` | `rust/crates/front-app/src/app.rs:306` | port the agent detail/run page |
| `/chat/*rest` | `StubPage "Chat"` | `rust/crates/front-app/src/app.rs:307` | port the chat surface |
| `/inbox/*rest` | `StubPage "Inbox"` | `rust/crates/front-app/src/app.rs:308` | port the inbox surface (thread list, triage, thread detail) |
| `/home` | `StubPage "Home"` | `rust/crates/front-app/src/app.rs:309` | port the home page (page-layout customisation) |
| `/page/:id` | `StubPage "Page"` | `rust/crates/front-app/src/app.rs:310` | port a custom page view |
| `/dpa` | `StubPage "Data processing"` | `rust/crates/front-app/src/app.rs:311` | port the data-processing-agreement page |

Real pages already mounted: `/welcome` (`AuthPage`), `/objects/:plural`, `/objects/:plural/:id`
(`RecordIndexPage`), `/object/dashboard/:id` (`DashboardPage`), `/object/:singular/:id`
(`RecordShowPage`), `/settings/*rest` (`SettingsPage`), `/gallery`. The catch-all
`path!("*rest")` renders `NotFoundPage`, so an unmigrated reference path is indistinguishable from a
404 by URL alone — `rust/tools/fe-route-census.py` (lane `feature/fe-route-census`) measures the
declaration set and the live DOM per route.

### Cell-renderer coverage census (2026-12-03, open task 209)

The goal lists "mọi cell renderer" as in-scope, and no ledger row covered it, so the port's own
dispatch was enumerated (not inferred): the display renderer is
`front-core/src/record_fields.rs:421` (`record_cell_content`, reached from
`front-app/src/record_index.rs:1377` and `record_views.rs:265`), and the editable type gate is
`is_record_form_field_type` (`front-core/src/record_fields.rs:614-637`), which lists **21** of the
**25** published `FieldMetadataType` values (`metadata/api/selection.rs`, entry `FieldMetadataType`).

The four values outside that list, and everywhere else they appear in the frontend, measured:

| type | render dispatch | editable gate | filter | sort | aggregate | open question |
| --- | --- | --- | --- | --- | --- | --- |
| `NUMERIC` | reached through the text arm `record_fields.rs:417` | absent | `record_filters.rs:109,211` | via `NUMBER` | — | does the reference emit a distinct numeric cell (formatting/alignment) rather than the text arm? |
| `RATING` | not in the arm list | absent | `record_index.rs:1104,1123` | yes | `record_aggregates.rs:127,158` | Twenty's star cell + `RatingInputCell` editor have no port counterpart |
| `POSITION` | not in the arm list | absent | `record_filters.rs:109,211` | `record_order.rs:205` | — | the reference renders the workflow-position label; the port excludes it from widget fields at `side_panel.rs:279` |
| `TS_VECTOR` | not in the arm list | absent | — | — | — | expected excluded (upstream hides `searchVector`); needs a positive capture, not an assumption |

**Not a parity claim:** this table is one-sided (port source). Closing task 209 requires, per type, a
two-sided capture — reference DOM + computed style of the rendered cell from the running
`twenty-ref` (:3001, read-only; `workflowPosition` carries real `POSITION` values) against the port's
cell for the same field, plus the hover/edit-mode portal and the empty-value state. Where the
reference workspace has no field of that type (`RATING`), the ceiling must be recorded and the
contract derived from the upstream component
(`packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordTableCellDisplayMode.tsx`,
`RecordTableCellDisplayContainer.tsx`) with a port-side DOM test, exactly as the record-chip-hue lane
did — the row may not be marked closed on upstream reading alone.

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

#### U1 close-out — authenticated overlay visual diff (2026-12-01)

Reference captured live from an authenticated Twenty 2.61.0 workspace (login
form, `ws-…localhost:3001`) through the workspace switcher / column-header menus
and the `Sort`/`Filter` FloatingUi panel. Port measured through the same CDP path
against the edited `primitives.css`. Evidence:
`parity/overlays/reference-capture.json`,
`parity/overlays/reference-modal-probe.json`,
`parity/overlays/u1-overlay-diff.json`,
`parity/overlays/fixture-{before,after}.json`.

Ground truth: every overlay Twenty opened renders the shared container
`_popup_zlrze_5 _content_wvat8_1` at **border-radius 16px + corner-shape
superellipse(2.2)**, `1px solid` p3 `0.922` border, background p3 `1 1 1 / 0.5`,
`box-shadow-strong`, backdrop blur, transition `0.15s ease-out`. Menu items sit at
**radius 12px, padding `0px 4px`, min-height 32px, gap 8px, color p3 `0.4`**.

Deltas measured on the port build and their state after this change
(`crates/front-app/assets/primitives.css`):

| Surface | Property | Reference | Port before | Port after |
| --- | --- | --- | --- | --- |
| popover | border-radius | 16px | 32px | 16px |
| dialog | border-radius | 16px (shared) | 32px | 16px |
| tabs-content | border-radius | 16px (shared) | 32px | 16px |
| menu-container | border-radius | 16px | 16px | 16px |
| menu-item | border-radius | 12px | 8px | 12px |
| menu-item | padding | 0px 4px | 4px | 0px 4px |
| menu-item | color | p3 0.4 (secondary) | p3 0.2 (primary) | p3 0.4 (secondary) |

The over-rounding came from the `@supports (corner-shape: squircle)` block
(`primitives.css:578`) selecting `--t-border-radius-lg` (32px in the squircle
scale) for dialog/popover/tabs-content; it now selects
`--t-border-radius-md` (16px) and also covers `.t-menu-root`/`.t-select-popup`.
The active squircle radius scale lives inside that same `@supports` guard in
`crates/front-ui/theme/generated/tokens-light.css:1022` (sm 8 / md 16 / lg 32), so
Twenty's 16px overlay container is its `md`, not `lg`.

Release frame timings: popover and menu unmount on a 150 ms `TimeoutFuture`
(`popover.rs`, `menu.rs`) matching the `0.15s ease-out` CSS transition and an
`ease-in` exit; dialog unmounts on a 300 ms `TimeoutFuture` (`dialog.rs`) matching
the `0.3s ease-out` transition. Enter/exit budgets equal the transition length, so
each animation plays out before the node is removed. No Rust component logic was
changed — focus trap/return, Escape stacking, scroll lock and typeahead behavior
from `parity/overlays/browser-evidence.json` is untouched.

Residuals (not asserted as closed):
- Menu group label: reference header/title is 13px / weight 500 / color p3 `0.2`;
  the port `.t-menu-groupLabel` (`primitives.css:391`) uses `--t-font-size-sm` +
  `--t-font-color-tertiary`. No distinct live group-label node was isolated to
  confirm the exact target, so it was left unchanged.
- No genuine centered Modal (dark scrim + opaque container) surfaced in the
  authenticated workspace: create/row/options all open the shared 16px FloatingUi
  popover, so the dialog radius is set from that shared container rather than a
  separately measured Modal.
- Backdrop-filter: reference reports `blur(12px) saturate(2) contrast(0.5) …`
  while `--t-blur-medium` encodes `saturate(200%) contrast(50%)` — same blur
  radius, unitless vs percentage functional notation.
- The design-system gallery did not consistently mount the panels across runs, so
  the deterministic static fixture (`parity/overlays/fixture.html` plus
  `fixture-{before,after}.json`) is the authoritative visual measurement; existing
  open/close behavior remains covered by `parity/overlays/browser-evidence.json`.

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
- Runtime workspace metadata uses a single-flight cache with revision-based
  invalidation; current-user permissions and public client config feed command and
  settings context. Conditional availability uses a bounded safe expression parser.
- Metadata-event E2E (2026-12-02): the invalidation decision is a pure
  `metadata_event_action` in `crates/front-core/src/metadata_store.rs`, wired at
  `crates/front-app/src/record_index.rs:1262`. A live CDP capture against an
  authenticated port server serving this branch's wasm bundle
  (`parity/metadata-cache-e2e-evidence.json`) measured: initial load = one
  `onEventSubscription` POST plus a bounded cache batch (1 `objects` + 3 `getViews`)
  regardless of consuming components; an idle 6s window = 0 cache refetches; each real
  metadata mutation (`createView` visibility `UNLISTED`, which rotates
  `flatViewMaps:{ws}:hash` on the server) produced exactly one cache-refresh cycle over
  the open subscription. The single-flight guard and one-clear-then-refetch behaviour are
  in `crates/front-app/src/records.rs:162-214`. The repeated-hash→skip branch is covered
  by the native decision tests in `crates/front-core/src/metadata_store.rs` (a distinct
  hash refreshes once, a repeated hash does not, replaying one stream refreshes only on
  first-seen hashes); a live same-hash SSE frame cannot be forced in the browser because
  every metadata write rotates to a new UUID, and server-side hash rotation plus the
  `metadataEvents` payload are covered by the existing tokio tests in
  `crates/server/src/events/{gate,registry}.rs`. A read-only reference cadence capture
  (`parity/reference-cache-cadence-evidence.json`) logged into the Twenty app, fired the
  people query, and recorded 0 requests across an idle 6s window — the reference does not
  poll either.
- Remaining: groups, aggregates, drag/drop and the reference-side invalidate-on-change is
  not directly measurable read-only (a mutation would be required).

### U4: record index/show

Files: `crates/front-app/src/{record_index,record_views,pages,record_order}.rs`.

- Status: `IMPLEMENTED` for metadata-derived labels, index/show fields, composite and
  relation display, search/sort, create/edit drafts and generic field editors.
- The 240-slot virtual window is unchanged; descriptor lists are computed once per
  metadata response rather than per row.
- Standard INDEX view seeding and the shared metadata cache are in place.
- The routed record side panel renders a real record for the first time: opening a
  row deep-links to the record, the field list comes from metadata, and Escape
  restores the list route with no leftover inert background. The projector no longer
  turns a relation field without relation metadata into a scalar column, which is what
  had been answering `Column "accountOwnerForCompanies" does not exist on
  "workspaceMember"` in the panel body.
- The record index filter builder is browser-exercised against a live workspace
  session: metadata-driven field list (including many-to-one relations), rule
  add/edit/remove, apply narrowing the server query and the visible rows, and the
  header count following the result (`parity/ui/record-filter-evidence.json`).
  The live-update subscription is memoized on the object and ignores a repeated
  metadata collection hash, which removed a 512-request-per-eight-seconds reload
  loop on that page.
- Remaining: groups, aggregates, drag/drop and
  authenticated visual comparison. The browser record route currently redirects to
  `/welcome` without a session.

### Shell: contextual command menu and routed panel

Files: `crates/front-app/src/{command_menu,side_panel}.rs`.

- Status: `IMPLEMENTED`. Object navigation/create commands, metadata commands,
  object/record/selection context, permission/conditional availability, hotkeys and
  global record search are wired. The panel uses `/objects/:plural/:id` deep links,
  a history stack, back/forward, bounded resize, close/Escape, focus restoration,
  background inertness and shared scroll locking.
- Command-menu browser evidence covers Cmd-K, `/`, input focus, ARIA active descendant,
  command-menu-over-Modal stacking, top-only Escape, focus return and overflow
  restoration: `parity/ui/command-menu-evidence.json` and
  `parity/ui/command-menu.png`.
- Remaining: authenticated metadata/search/conditional-command behavior, routed-panel
  record E2E and side-by-side visual diff.

### U5: settings leaves

File: `crates/front-app/src/settings.rs`.

- Status: `IMPLEMENTED` for seven permission-gated routes, real current-user profile
  fields, active Data Model links and persistent Light/Dark theme selection.
- Members, Roles, API keys and General retain explicit unavailable states until their
  backend modules land; they are not represented as finished editors.
- 2026-12-01: navigation now uses the reference `User` / `Workspace` / `Other` grouping over the
  12-variant section model, and the profile page gained the reference sectioned DOM. See
  "Live settings-plane measurement (2026-12-01)" for the residual leaf-content and live-capture
  gaps; the placeholder status of the un-ported leaves above is unchanged.

## Evidence that must not be reused

- Password/sign-in/toast ledgers are marked legacy in FEATURE-PARITY.md.
- `parity/ui/welcome-diff.json` contains 157 differences despite older prose saying 12.
- `head-command-menu-reference.json` and `head-record-show-reference.json` landed on
  `/welcome`; they do not certify those product surfaces.
- `parity/people-index/` and `parity/record-show/` contain only Nudge PNGs.
- Existing UI JSON omits candidate commit/build, fixture and authenticated state.

## Live page-layout API parity (2026-11-30)

Measured against the live reference and the live Nudge server, both read-only except for
the additive Nudge measurement account.

- Reference: `core."pageLayout"` row counts in the `twenty-ref` container are
  RECORD_FORM 37, RECORD_PAGE 21, DASHBOARD 1. The reference front requests
  `getPageLayouts(pageLayoutType: RECORD_PAGE)` and
  `getPageLayouts(pageLayoutType: RECORD_FORM)`.
- Nudge on main: `getPageLayouts(pageLayoutType: RECORD_FORM)` returns 37 layouts with
  nested tabs and widgets, `findAllRecordFormPageLayouts` returns the same 37, and
  `findAllRecordPageLayouts` returns 21. The counts match the reference per type.
- Evidence: `parity/reference/reference-vs-nudge-page-layouts-2026-11-30.json`,
  `parity/reference/reference-page-layouts-response-2026-11-30.json`, and
  `parity/reference/reference-view-wire-2026-11-30.json`.
- Still unverified: the rendered reference panel for page-layout widgets, and the
  reference response body for a workspace that owns page layouts (the measurement
  account is not a member of the workspace that owns them, so the reference query
  answered with an empty list while the schema shape was confirmed by the GraphQL
  validation errors on the required sub-selections).

## Live welcome-plane measurement (2026-11-30)

Measured with the live reference (`twenty-ref` on http://127.0.0.1:3001) against the
Nudge front dev server on http://127.0.0.1:3023, using
`rust/tools/ui-parity-scenarios.mjs --scenario welcome` with Chrome for Testing.
Artifacts: `parity/ui/welcome-reference.json`, `parity/ui/welcome-nudge.json`,
`parity/ui/welcome-reference.png`, `parity/ui/welcome-nudge.png`, `parity/ui/welcome-diff.json`.

- Differences: 137 in total; 4 of them are attributable to branding
  (workspace name and the Nudge/Twenty letter), the rest are real divergences.
- Open tasks, with the exact measured values:
- `selectors.badge.children[0].rect.bottom`: reference=561.515625, nudge=561.5
- `selectors.badge.children[0].rect.right`: reference=692.0625, nudge=693.078125
- `selectors.badge.children[0].rect.width`: reference=11.875, nudge=9.84375
- `selectors.badge.children[0].rect.x`: reference=736.0625, nudge=737.078125
- `selectors.badge.children[0].rect.y`: reference=322.484375, nudge=322.5
- `selectors.badge.children[0].text`: reference='M', nudge='N'
- `selectors.badge.rect.bottom`: reference=557.515625, nudge=557.5
- `selectors.badge.rect.y`: reference=318.484375, nudge=318.5
- `selectors.badge.style.background`: reference='color(display-p3 0.277 0.087 0.182) none repeat scroll 0% 0% / auto padding-box border-box', nudge='color(display-p3 0.896 0.94 0.76) none repeat scroll 0% 0% / auto padding-box border-box'
- `selectors.badge.style.backgroundColor`: reference='color(display-p3 0.277 0.087 0.182)', nudge='color(display-p3 0.896 0.94 0.76)'
- `selectors.badge.style.border`: reference='0px none color(display-p3 0.966 0.834 0.906)', nudge='0px none color(display-p3 0.222 0.25 0.128)'
- `selectors.badge.style.color`: reference='color(display-p3 0.966 0.834 0.906)', nudge='color(display-p3 0.222 0.25 0.128)'
- `selectors.badge.style.outline`: reference='color(display-p3 0.966 0.834 0.906) none 3px', nudge='color(display-p3 0.222 0.25 0.128) none 3px'
- `selectors.badge.text`: reference='M', nudge='N'
- `selectors.badgeFallback.attributes.aria-hidden`: reference='true', nudge=None
- `selectors.badgeFallback.rect.bottom`: reference=561.515625, nudge=561.5
- `selectors.badgeFallback.rect.right`: reference=692.0625, nudge=693.078125
- `selectors.badgeFallback.rect.width`: reference=11.875, nudge=9.84375
- `selectors.badgeFallback.rect.x`: reference=736.0625, nudge=737.078125
- `selectors.badgeFallback.rect.y`: reference=322.484375, nudge=322.5
- `selectors.badgeFallback.style.border`: reference='0px none color(display-p3 0.966 0.834 0.906)', nudge='0px none color(display-p3 0.222 0.25 0.128)'
- `selectors.badgeFallback.style.color`: reference='color(display-p3 0.966 0.834 0.906)', nudge='color(display-p3 0.222 0.25 0.128)'
- `selectors.badgeFallback.style.outline`: reference='color(display-p3 0.966 0.834 0.906) none 3px', nudge='color(display-p3 0.222 0.25 0.128) none 3px'
- `selectors.badgeFallback.style.width`: reference='11.875px', nudge='9.84375px'
- `selectors.badgeWrap.children[0].rect.bottom`: reference=557.515625, nudge=557.5
- `selectors.badgeWrap.children[0].rect.y`: reference=318.484375, nudge=318.5
- `selectors.badgeWrap.children[0].text`: reference='M', nudge='N'
- `selectors.badgeWrap.rect.bottom`: reference=555.515625, nudge=555.5
- `selectors.badgeWrap.rect.y`: reference=316.484375, nudge=316.5
- `selectors.badgeWrap.style.textAlign`: reference='start', nudge='center'
- `selectors.badgeWrap.tag`: reference='DIV', nudge='SPAN'
- `selectors.badgeWrap.text`: reference='M', nudge='N'
- `selectors.brand.attributes.data-duration`: reference='normal', nudge=None
- `selectors.brand.children[0].rect.bottom`: reference=567.515625, nudge=567.5
- `selectors.brand.children[0].rect.y`: reference=284.484375, nudge=284.5
- `selectors.brand.children[0].tag`: reference='DIV', nudge='A'
- `selectors.brand.children[0].text`: reference='M', nudge=''
- `selectors.brand.children[1].rect.bottom`: reference=None, nudge=555.5
- `selectors.brand.children[1].rect.height`: reference=None, nudge=28
- `selectors.brand.children[1].rect.right`: reference=None, nudge=684
- Reference structure behind those values: `Logo.tsx` renders the logo container
  (element carrying the `AnimatedEaseIn` fade-in class and `data-duration`) with the
  logo link plus a div wrapping `Avatar` (`size="lg"`, `shape="square"`,
  `colorSeed=getWorkspaceAvatarColorSeed(placeholder)`, which is `getAvatarInitial`).
  Nudge's welcome screen still hand-writes that badge markup in
  `crates/front-app/src/auth.rs` instead of using the ported `Avatar` component in
  `crates/front-ui/src/components/avatar.rs`.
- The Nudge side of this measurement ran against the isolated `nudge_ui_parity`
  database on 127.0.0.1:5444 with the API on :3000 and the front dev server on :3023;
  the reference database was only read.

## Live objects-plane measurement (2026-11-30, Nudge side)

Measured with `rust/tools/capture-reference-wire.mjs` against the Nudge server on
http://127.0.0.1:3000, navigating to `/objects/people`.
Artifacts: `parity/ui/nudge-people-wire-2026-11-30.json` and
`parity/ui/nudge-people-empty.png`.

- The People route renders the shell: workspace sidebar, the `People` title with
  its count, `Add person`, the `All` filter chip, the `Columns` menu and the
  record surface.
- After the sign-in fix the record plane loads. The captured wire log of the
  real form login holds 30 requests: `signIn`, `getAuthTokensFromLoginToken`,
  `currentUser`, the metadata queries and the record query
  `POST /graphql` with `query FindManyPeople($orderBy: [PersonOrderByInput],
  $first: Int) { people(orderBy: $orderBy, first: $first) { ... } }`. The grid
  renders the `People` count 2, the column headers `Name`, `Emails`,
  `Created by`, `Company`, `Phones`, `Creation date`, `Job Title`, `Linkedin`,
  two rows and `Showing 2 of 2`.
- The record request goes to `/graphql`, not to `/metadata` and not to
  `/rest/`. A capture that only records `/metadata` and `/rest/` misses it
  entirely and makes a working plane look empty; the harness now records
  `/graphql` too.
- The record request itself, measured on a second run of the same harness
  against the same route: `POST http://127.0.0.1:3000/graphql` with
  `query FindManyPeople($orderBy: [PersonOrderByInput], $first: Int) { people(
  orderBy: $orderBy, first: $first) { edges { node { ... } cursor } pageInfo {
  hasNextPage hasPreviousPage startCursor endCursor } totalCount } }` and the
  variables `{"orderBy": [{"name": {"firstName": "AscNullsLast"}}, {"name":
  {"lastName": "AscNullsLast"}}, {"position": "AscNullsFirst"}], "first": 60}`.
  The reference sends the same operation on the same path, with the variable
  contract of the next section.
- The date columns of the grid ignored the display format the metadata API
  already serves. The measured `objects` response of the person object carries
  `settings: {"displayFormat": "RELATIVE"}` on `createdAt` (`Creation date`)
  and on `updatedAt` (`Last update`), and the ported standard field metadata
  keeps the same settings
  (`crates/server/src/standard_objects/definitions.rs`), but the grid rendered
  the raw ISO value `2026-11-30T15:58:46.641Z` where the reference grid
  renders the relative distance (`2 days ago` in
  `parity/reference/reference-view-wire-2026-11-30.json`). Upstream takes the
  format from the field settings
  (`packages/twenty-front/src/modules/ui/field/display/components/DateTimeDisplay.tsx`
  and `packages/twenty-front/src/modules/localization/utils/formatDateISOStringToRelativeDate.ts`
  in Twenty 2.61.0).
  `crates/front-core/src/date_format.rs` formats `DATE_TIME` and `DATE` values
  from the field settings and `crates/front-core/src/record_fields.rs` routes
  those two field types through it.
  Measured after the change on the same route and the same rows
  (`parity/ui/nudge-people-wire-relative-date-2026-11-30.json` and
  `parity/ui/nudge-people-rows-relative-date-2026-11-30.png`): the
  `Creation date` column reads `30 minutes ago` where it read
  `2026-11-30T15:58:46.641Z` before, the `Emails` column still reads
  `123@gmail.com`, the grid still reads `People 2` and `Showing 2 of 2`.
  The relative distance is computed in UTC; upstream formats it in the
  timezone of the user, which the port does not carry yet.
- Record transport, measured on both sides with a full network trace of the
  route: the reference front loads the people rows with `POST /graphql` and
  the operation `FindManyPeople`, the same transport and the same operation
  name Nudge uses. The only request whose URL carries `/people` is the
  document request of the route itself, `GET /objects/people`, which is the
  page and not a records call; the trace of the route lists that document
  request, `manifest.json`, the launcher icons, `POST /metadata` and
  `POST /graphql`. The capture that the `GET /people` note cites
  (`parity/reference/reference-view-wire-2026-11-30.json`) holds four `GET`
  entries and all four are the `/assets/*.js` chunks, and it holds no
  `FindManyPeople` operation because the harness filter of that run did not
  record `/graphql`. The upstream front posts the record query to
  `${REACT_APP_SERVER_BASE_URL}/graphql`
  (`packages/twenty-front/src/modules/apollo/hooks/useApolloFactory.ts:52` in
  Twenty 2.61.0). What differs is the request shape: the variable contract,
  the total count and the creator of the row, listed as open tasks below.
- Cause of the earlier empty grid, measured: the welcome form could not
  complete the sign-in, because the frontend calls the GraphQL mutations
  `signIn` and `getAuthTokensFromLoginToken`
  (`crates/front-app/src/auth.rs:348` and `crates/front-app/src/auth.rs:368`)
  and the metadata API answered `Cannot query field "signIn" on type "Query"`.
  Both operations exist now and are measured below.
- Injecting a session token into `localStorage` (`nudge.token`,
  `nudge.workspaceId`) does not reach the record plane: the application only
  requests `currentUser` after the sign-in flow, so no permission context and
  no record request exist. The capture harness therefore has to drive the real
  form; the optional token branch in the harness is not a substitute.
- Environment finding, not a product defect: the scratch database
  `nudge_ui_parity` carried a `core."signingKey"` row whose encrypted private
  key was sealed with a different encryption key than the running server, so
  every password path answered `500 no encryption key matches the envelope
  key id`. Deactivating that stale row lets the server mint a fresh signing
  key with its own key and the password endpoints answer `200` again. The
  reference database was not touched.

### Side-by-side objects-plane comparison (2026-11-30)

Artifacts, all measured on the route `/objects/people` with a real form login on
both sides:

- `parity/reference/reference-people-wire-2026-11-30.json` and
  `parity/reference/reference-people-2026-11-30.png`: the live reference on
  `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, captured with
  `tools/capture-reference-wire.mjs` and the harness filter that records
  `/graphql` as well. 49 requests, 24 distinct operations.
- `parity/ui/nudge-people-wire-2026-11-30.json`: Nudge on `http://127.0.0.1:3000`,
  30 requests.
- `parity/ui/objects-plane-wire-diff-2026-11-30.json`: the operation-by-operation
  comparison, produced by `tools/compare-objects-plane-wire.py`.
- `parity/ui/objects-reference.json`, `parity/ui/objects-nudge.json`,
  `parity/ui/objects-diff.json` and the two PNGs: the DOM structure, the computed
  styles and the pixels, produced by
  `tools/ui-parity-scenarios.mjs --scenario objects` (the scenario signs in on
  both sides before it captures).

The wire comparison groups the operations by role. Ten roles are sent by both
sides, twelve by the reference only, none by Nudge only.

Shared roles, with the measured difference:

| role | reference | Nudge |
|---|---|---|
| records | `FindManyPeople($filter, $orderBy, $lastCursor, $limit, $offset)`, `people(filter:, orderBy:, first: $limit, after: $lastCursor, offset: $offset)` | `FindManyPeople($orderBy, $first)`, `people(orderBy:, first: $first)` |
| records, order | `{"filter": {}, "limit": 60, "orderBy": [{"position": "AscNullsFirst"}]}` | `{"first": 60, "orderBy": [{"name": {"firstName": "AscNullsLast"}}, {"name": {"lastName": "AscNullsLast"}}, {"position": "AscNullsFirst"}]}` |
| views | `getViews(viewTypes: $viewTypes)`, three calls with `TABLE, KANBAN, CALENDAR, LIST`, `FIELDS_WIDGET` and `TABLE_WIDGET, KANBAN_WIDGET, LIST_WIDGET, CALENDAR_WIDGET` | `views(paging: { first: 200 }, filter: {})` plus `viewFields`, `viewFilters`, `viewSorts` |
| object metadata | `FindMinimalMetadata` and `ObjectMetadataItems` | one `objects(paging: { first: 100 }, filter: {})` |
| command menu items | `FindManyCommandMenuItems` | `commandMenuItems(paging: { first: 500 }, filter: {})` |
| current user | `GetCurrentUser`, with `timeZone`, `dateFormat`, `timeFormat`, `numberFormat`, `locale`, `colorScheme`, `uiScale` | `currentUser` with `id`, `email`, `firstName`, `lastName`, `isEmailVerified`, `currentUserWorkspace` |
| workspace by domain | `GetPublicWorkspaceDataByDomain`, with `subdomainUrl` and `customUrl` | `getPublicWorkspaceDataByDomain`, with `id` and `logo` |
| login token | `GetLoginTokenFromCredentials($email, $password, $captchaToken, $origin)` | `signIn(email:, password:)`, no captcha and no origin |
| token exchange | `getAuthTokensFromLoginToken($loginToken, $origin)` | the same operation, arguments inlined in the query text |
| event stream | `addQueryToEventStream` with `eventStreamId`, `queryId`, `operationSignature` | the same input shape |

Reference-only operations on this route, with the query text of the side that
sends them (`parity/ui/objects-plane-wire-diff-2026-11-30.json`,
`oneSidedOperations`, holds the full text of every one):

- `CheckUserExists` on `/metadata`:
  `query CheckUserExists($email: String!, $captchaToken: String) { checkUserExists(email: $email, captchaToken: $captchaToken) { exists availableWorkspacesCount isEmailVerified __typename } }`
- `GetLoginTokenFromCredentials` on `/metadata` is the reference sign-in
  operation; the reference surface answers `Cannot query field "signIn" on
  type "Query"`, so `signIn` is not part of the reference capture, upstream
  serves it from the core-module schema and Nudge hosts it on its single
  metadata surface.
- `FindManyApplications` on `/metadata`:
  `query FindManyApplications { findManyApplications { id name description logoUrl version universalIdentifier applicationRegistrationId applicationRegistration { id latestAvailableVersion sourceType __typename } requestedRoleId grantRoleId __typename } }`
- `ObjectMetadataItems` on `/metadata`: the fragment
  `ObjectMetadataFields on Object { id universalIdentifier nameSingular namePlural labelSingular labelPlural … fieldsList { … } }`
- `FindAllViews`, `FindFieldsWidgetViews` and `FindTableWidgetViews` on
  `/metadata`, all of them `getViews(viewTypes: $viewTypes)`:
  `query FindAllViews($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) { ...ViewFragment __typename } }`
- `FindAllRecordPageLayouts` and `FindAllRecordFormPageLayouts` on `/metadata`:
  `query FindAllRecordPageLayouts { getPageLayouts(pageLayoutType: RECORD_PAGE) { ...PageLayoutFragment __typename } }`
- `FindManyLogicFunctions` on `/metadata`:
  `query FindManyLogicFunctions { findManyLogicFunctions { ...LogicFunctionFields __typename } }`
- `FindManyNavigationMenuItems` on `/metadata`:
  `query FindManyNavigationMenuItems { navigationMenuItems { ...NavigationMenuItemQueryFields __typename } }`
- `FindManyFrontComponents` on `/metadata`:
  `query FindManyFrontComponents { frontComponents { id name applicationId builtComponentChecksum … __typename } }`
- `MyConnectedAccounts` on `/metadata`:
  `query MyConnectedAccounts { myConnectedAccounts { id handle provider authFailedAt … __typename } }`
- `TrackAnalytics` on `/metadata`:
  `mutation TrackAnalytics($type: AnalyticsType!, $event: String, $name: String, $properties: JSON) { trackAnalytics(type: $type, event: $event, name: $name, properties: $properties) { success __typename } }`
- `AggregatePeople` on `/graphql`:
  `query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount __typename } }`
- `FindOneWorkspaceMember` on `/graphql`:
  `query FindOneWorkspaceMember($objectRecordId: UUID!) { workspaceMember(filter: {id: {eq: $objectRecordId}}) { … __typename } }`

The record transport, measured with a full network trace of the route on the
live reference: the rows arrive with `POST /graphql` and the operation
`FindManyPeople`, the same transport and the same operation name Nudge uses.
The only request whose URL carries `/people` is the document request of the
route itself, `GET /objects/people`, which is the page and not a records
call; the trace of the route lists that document request, `manifest.json`, the
launcher icons, `POST /metadata` and `POST /graphql`. The capture
`parity/reference/reference-view-wire-2026-11-30.json` holds four `GET`
entries and all four are the `/assets/*.js` chunks, and it holds no
`FindManyPeople` operation because the harness filter of that run did not
record `/graphql`.

The DOM and pixel comparison reports 601 differences
(`parity/ui/objects-diff.json`), the reference measuring 1440x900 at a device
pixel ratio of 2 and the Nudge surface the same viewport. The Nudge side of
that comparison is the bundle of this branch, served by a second server
instance on `http://127.0.0.1:3041` against a copy of the scratch database, so
the app and the API share one origin the way they do on `:3000`. The measured
differences are listed as open tasks below; the column headers now carry the
field icon and the 13px/400 label the reference measures, the rest is still
open.

Difference profile of `rust/parity/ui/objects-diff.json` (601 differences at tolerance 0,
captured before the layout fixes): geometry dominates — height 54, width 54, bottom 51, right 49,
x 46, y 46 — followed by structure: tag 39, text 38, display 9, role 8, then box styles:
min-width 7, align-items 7, border 7, padding 7, white-space 7, text-align 7, background 6,
background-color 6, gap 6, max-* 12, overflow 18, z-index 6, inset 6, position 6. Colors are
almost absent from the diff, which matches the icon-color audit: the port threads the right
tokens and the remaining work is layout, structure and the missing rows.

Open tasks, in the order of the plane:

1. The record query does not carry the variable contract the reference sends.
   `crates/front-core/src/query_builder.rs:40` declares `$first`; the reference
   sends `query FindManyPeople($filter: PersonFilterInput, $orderBy:
   [PersonOrderByInput], $lastCursor: String, $limit: Int, $offset: Int) {
   people(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor
   offset: $offset) { edges { node { … } cursor } pageInfo { hasNextPage
   hasPreviousPage startCursor endCursor } totalCount } }`
   (`parity/reference/reference-people-wire-2026-11-30.json`).
2. The record query never sends a filter, so the `filter: $filter` argument
   the reference sends is absent (`crates/front-core/src/query_builder.rs:72`).
3. The total count travels inside the list query; the reference sends a
   separate `AggregatePeople` on `/graphql`.
4. The `Created by` column is filled from the `createdBy` node embedded in the
   record selection; the reference resolves the member with a separate
   `FindOneWorkspaceMember` query on `/graphql`.
5. The views operation is `views(paging, filter)`
   (`crates/server/src/metadata/api/handlers.rs:138`); the reference sends
   `getViews(viewTypes: $viewTypes)`.
6. The view fields, filters and sorts travel as three separate operations;
   the reference nests `viewFields`, `viewFieldGroups`, `viewFilters`,
   `viewFilterGroups`, `viewSorts` and `viewGroups` into the view selection.
7. The current-user DTO does not carry the user preferences `timeZone`,
   `dateFormat`, `timeFormat`, `numberFormat`, `locale`, `colorScheme` and
   `uiScale` (`crates/server/src/metadata/api/handlers.rs:1667`). `core."user"`
   holds `locale` only, so the date and time preferences need a core migration
   before the frontend can format in the timezone of the user.
8. The row order falls back to the label identifier field when the view
   declares no sort (`crates/front-app/src/record_index.rs:754` and
   `crates/front-app/src/record_index.rs:2554`); the reference sends
   `{"orderBy": [{"position": "AscNullsFirst"}]}` for the same view, and the
   upstream rule that produces it orders by the sorts of the view and appends
   `position: 'AscNullsFirst'`
   (`packages/twenty-front/src/modules/object-record/object-sort-dropdown/utils/turnSortsIntoOrderBy.ts:96`).
   The port materialises its own default in the sort control of the filter bar
   (`crates/front-app/src/record_index.rs:2099`), which writes a view sort when
   the user picks one, so the order only aligns with the reference once that
   control stops shipping a default sort of its own.
9. The column widths are `minmax(160px, 1fr)`
   (`crates/front-app/src/record_index.rs:1506` and
   `crates/front-app/assets/style.css:326`); the reference measures 210px for
   the `Name` column and 150px for the others.
10. The column header has no resize separator and no add-column button
    (`crates/front-app/src/record_index.rs:451`); the reference renders both.
11. The table has no `+ Add New` row; the reference renders it under the last
    row (`crates/front-app/src/record_index.rs:2391`).
12. The aggregates row is wired (`crates/front-app/src/record_aggregates.rs:338`,
    rendered from `crates/front-app/src/record_index.rs:2926`) and its leaf texts match
    the reference live capture exactly, but three differences remain open: the aggregate
    operation dropdown is absent (only a static caret,
    `crates/front-app/src/record_aggregates.rs:374`), the values are computed client-side
    over the fetched page instead of the server-side aggregate query upstream uses, and
    the footer cell boxes inherit the 160px column grid and the 32px drag/checkbox column
    from item 9 and item 15, so the leaf widths measure 118px against the reference 183px.
13. The `Name` cell renders the plain name; the reference renders the avatar
    chip with the initial next to it
    (`crates/front-core/src/record_fields.rs`).
14. The `Created by` cell renders nothing; the reference renders a chip with
    the fallback glyph.
15. The header cell box is the label box, 16px; the reference measures a 32px
    cell.
16. The header cell has no tooltip; the reference carries `Contact's name` and
    `Contact's Emails`.
17. The table toolbar differs: the reference renders the view name
    (`All People`), `Filter`, `Sort` and `Options`; Nudge renders the view chip
    (`All`), `Columns` and a page header with `Search`, `Filter` and
    `Add person` (`crates/front-app/src/record_index.rs:2180` and
    `crates/front-app/src/record_index.rs:2258`).
18. The record plane sends `FindManyPeople` four times per page load, because
    the event-stream registration bumps the revision that re-runs the load
    effect (`crates/front-app/src/record_index.rs:1048`).
19. The sign-in credentials travel in the query text of the mutation
    (`crates/front-app/src/auth.rs:348` and `crates/front-app/src/auth.rs:368`);
    the reference sends them as variables.
20. The reference-only operations of this route are not sent by Nudge at all;
    the page layout operations in particular have no counterpart on the objects
    plane.

### Upstream placement of the sign-in operations
Measured against the live reference on 2026-11-30: `POST /metadata` on the
workspace origin `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with
`mutation signIn { signIn(email: ..., password: ...) { availableWorkspaces {
availableWorkspacesForSignIn { id loginToken } } } }` answers HTTP 200 with the
GraphQL error `Cannot query field "signIn" on type "Query".` Introspection is
refused the same way.

In the upstream source the two operations exist
(`packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts`
defines `signIn` and `getAuthTokensFromLoginToken` with the upstream argument
names and response shapes), but they are served by the core-module schema and
not by the workspace-domain metadata endpoint. Nudge has a single metadata
surface, so the two operations are exposed there as public operations, reusing
the existing auth service. The operation names, arguments and response shapes
follow upstream; the hosting surface is the recorded divergence.

### Measured sign-in behaviour (2026-11-30)

Measured against the running Nudge server on http://127.0.0.1:3000 with the
signed-in probe account of the `nudge_ui_parity` scratch database.

- `mutation signIn { signIn(email, password) { availableWorkspaces {
  availableWorkspacesForSignIn { id loginToken } } } }` answers `200` and
  returns the workspace `aa77ebe9-93b9-421f-9b26-90f16b9043af` with a login
  token; the second workspace of the same user is returned as its own entry.
- `mutation ex { getAuthTokensFromLoginToken(loginToken, origin) { tokens {
  accessOrWorkspaceAgnosticToken { token } } } }` answers `200` with a token
  whose claims carry `workspaceId` equal to the login token's workspace.
- A wrong password answers a GraphQL error with code `UNAUTHENTICATED`, not a
  `500`.
- The workspace comes from the login-token claim, not from the `origin`
  argument; the `origin` is rejected only when it carries a subdomain or a
  custom domain that does not match the workspace.
- The browser form login on `/welcome` now drives `signIn`, then
  `getAuthTokensFromLoginToken`, then `currentUser`, all visible in the
  captured wire log of the real form flow.
- The credentials travel in the query text of the ported front, not in the
  GraphQL variables: the captured request body is
  `{"query": "mutation signIn { signIn(email: \"probe@local.test\", password:
  \"...\") { ... } }"}`. Upstream sends them as variables
  (`{"operationName": "GetLoginTokenFromCredentials", "variables": {"email":
  "...", "password": "...", "origin": "..."}}` in
  `parity/reference/reference-view-wire-2026-11-30.json`), so a query log
  keeps the credential out of the statement text. Not changed here: the
  sign-in surface belongs to the sign-in lane.

Still open: the side-by-side comparison of this plane against the reference on
the same action. The reference capture of `/objects/people` lives in
`parity/reference/reference-view-wire-2026-11-30.json` (43 requests, 20
distinct operations); the Nudge capture of the same route is
`parity/ui/nudge-people-wire-2026-11-30.json` (30 requests). The two are not
yet diffed operation by operation, and the reference DOM and pixels for the
populated grid are not captured yet.

### Wire contract and toolbar live on main (2026-11-30 evening)

After merging the record-parity lanes and rebuilding, the live capture of
`/objects/people` on http://127.0.0.1:3000
(`rust/parity/ui/nudge-people-wire-upstream-contract-2026-11-30.json`,
`nudge-people-upstream-toolbar-2026-11-30.png`) sends the upstream operations:
`FindManyPeople($filter, $orderBy, $lastCursor, $limit, $offset)` with the
full connection selection, a separate `AggregatePeople($filter)
{ people { totalCount } }`, `FindAllViews` / `FindFieldsWidgetViews` /
`FindTableWidgetViews` through `getViews(viewTypes:)`, plus `signIn`,
the login-token exchange and `PublicWorkspaceData`. The toolbar renders the
view name (`All people`), `Filter`, `Sort` and `Options`.

RESOLVED and re-captured (`rust/parity/ui/nudge-people-wire-final-2026-11-30.json`,
`nudge-people-rows-final-2026-11-30.png`): after the server-side fix
(commit `706529b`, keep `totalCount` out of the schemaless record columns) was
built and the server restarted, the same browser capture renders the grid with
the count 2, two record rows including a relative `Creation date`
(`about 3 hours ago`, from the ported date formatting) and `Showing 2 of 2`,
with no error text. A direct POST /graphql replay of the exact
FindManyPeople document answers `totalCount: 2` with no errors for both
`offset: null` and `offset: 0`.

### Reference objects-plane capture (2026-12-01)

The capture harness now drives the reference end to end (the welcome gate needs its `Continue`
click before the sign-in form appears), so the reference side of the people grid is recorded:
`rust/parity/reference/reference-people-wire-final-2026-12-01.json` and
`reference-people-rows-final-2026-12-01.png`. The reference grid renders `People`, the view name
`All People`, `Filter`, `Sort`, `Options`, the columns Name, Emails, Created by, Company, Phones,
Creation date, Job Title, Linkedin, a row (`Bob Diaz`, `3 days ago`) and the `Add New` row.

Operation names the reference sends on this route (23 distinct) versus the Nudge capture:

- reference only: `CheckUserExists`, `FindAllRecordFormPageLayouts`, `FindAllRecordPageLayouts`, `FindManyApplications`, `FindManyCommandMenuItems`, `FindManyFrontComponents`, `FindManyLogicFunctions`, `FindManyNavigationMenuItems`, `FindMinimalMetadata`, `FindOneWorkspaceMember`, `GetCurrentUser`, `GetLoginTokenFromCredentials`, `GetPublicWorkspaceDataByDomain`, `MyConnectedAccounts`, `ObjectMetadataItems`, `TrackAnalytics`, `getAuthTokensFromLoginToken`
- Nudge only: `PublicWorkspaceData`, `ex`, `signIn`

`FindManyPeople` and `AggregatePeople` are present on both sides, and the upstream
`FindManyPeople` selection carries the connection-level `totalCount` the Nudge port now answers.
The remaining reference-only operations are the open backend surface items; the Nudge-only ones
are the port's own naming (`signIn`, `ex`, `currentUser`, `PublicWorkspaceData`) that have no
upstream counterpart by name.

### Rendered grid text, reference versus Nudge (2026-12-01)

`rust/tools/compare-objects-plane-text.py` compares the rendered text of both captures
(`reference-people-wire-final-2026-12-01.json` against `nudge-people-wire-final-2026-11-30.json`):
19 reference tokens against 28 Nudge tokens.

- Missing in Nudge: `Add New` (the add-record row at the bottom of the grid, open task 11),
  `B` / `Bob Diaz` (the reference renders the Name cell as an avatar chip with the initial, open
  task 13), `3 days ago` (fixture age; the format matches upstream `formatDistanceToNow`).
- Extra in Nudge: `P` (the workspace avatar next to the People title; the reference renders none
  there), `2` plus `· 2` (the record count is rendered twice, next to the title and inside the
  view chip; the reference renders it once, inside the view chip `All People · 1`), `-` and `→`
  (Nudge's empty-value placeholder and multi-value separator), `Showing 2 of 2` and `Load more`
  (Nudge's footer stays visible when every row is loaded).

### Pixel comparison of the objects plane (2026-12-01)

`rust/tools/compare-objects-plane-pixels.py` decodes two PNG captures without third-party
dependencies and reports the differing pixels. The reference and Nudge captures are both 756x356,
and 268922 of 269136 pixels differ - but that is a fixture difference, not a rendering verdict:
the reference workspace holds one person (`Bob Diaz`, created 2026-11-28T16:44:12.635Z, every other
field empty, position 0) while the Nudge parity workspace holds two rows without names.

The reference row, read only through the reference GraphQL API, is the fixture to copy into the
Nudge parity workspace for a meaningful pixel comparison: `name` Bob Diaz, `emails` empty,
`phones` empty, `companyId` null, `jobTitle` empty, `linkedinLink` empty, `createdAt` and
`updatedAt` 2026-11-28T16:44:12.635Z, `position` 0, `createdBy`/`updatedBy` source MANUAL.

Open task: seed the Nudge parity workspace with exactly that record (one row, same values, same
timestamps), re-capture both sides and re-run the pixel diff; until then the objects plane has no
pixel-level verdict, only the structural one recorded above.

### Fixture-matched grid comparison (2026-12-01)

The Nudge parity workspace was seeded with exactly the reference record (`Bob Diaz`, created
2026-11-28T16:44:12.635Z, every other field empty, position 0) so both grids show one row, and
both sides were re-captured: `rust/parity/reference/reference-people-wire-final-2026-12-01.json`
against `rust/parity/ui/nudge-people-wire-fixture-matched-2026-12-01.json`.

With identical data the text diff narrows to five items, and those are the remaining rendering
gaps of the objects plane:
- missing in Nudge: `Add New` (the add-record row under the last row);
- extra in Nudge: `P` (the workspace avatar next to the People title), `1` (the record count
  rendered again next to the title, the reference keeps it only inside the view chip
  `All People · 1`), `→` (the multi-value separator Nudge renders in empty cells), `Showing 1 of 1`
  and `Load more` (the footer stays visible although every row is loaded).

The pixel baseline for the same pair is 28096 of 269136 differing pixels (10.4%), measured with
`rust/tools/compare-objects-plane-pixels.py`; before the fixture matched, 268922 pixels (99.9%)
differed. The remaining pixel delta is the toolbar, the title area and the grid chrome.

### Welcome plane difference profile (2026-12-01)

The welcome capture diff (rust/parity/ui/welcome-diff.json, 57 differences) breaks down by
property into a concrete worklist. An earlier profile recorded 136 differences and blamed three
items that no longer reproduce - brand container `position: static` against `relative`, footer
`margin: 0` against `56px 0 0`, and form `min-height` - those were closed with the brand wrapper,
`.auth-heading-*`, `.auth-form-wrap`/`.auth-form-inner` and footer rules (see
rust/parity/ui/welcome-plane-alignment-2026-12-01.md), and a fresh capture of both sides confirms
it. The remaining 57 fall into four groups, only one of which is a code gap:

1. Badge letter, width and hue - 23 items. The reference badge shows `M` (workspace `My
   Workspace`), the port shows `N` (`Nudge`). The width delta (reference 11.875px against port
   9.84375px) is the glyph advance, not a box rule: the same span measured live on both origins
   gives `M=11.875`, `N=9.84375`, `A=9.21875`, `W=13.046875` on both sides
   (rust/parity/ui/welcome-glyph-probe-2026-12-01.json). The hue delta (reference
   `color(display-p3 0.352 0.111 0.221)` against port `0.335 0.165 0.132`) is the seed string, not
   a token: upstream `getWorkspaceAvatarColorSeed` re-exports `getAvatarInitial`, so the JS hash
   runs over the workspace initial (`M` -> crimson, `N` -> tomato) and the sheets are byte-identical
   (rust/parity/ui/welcome-theme-probe-2026-12-01.json). The port derives the seed the same way -
   `workspace_badge_seed` in rust/crates/front-app/src/auth.rs:58 feeding
   `color_seed=workspace_badge_seed(&display_name)` at auth.rs:193 - so the badge follows whatever
   name the public-data fetch resolves, and the unit test at auth.rs:552 pins the crimson and tomato
   values.
2. Heading text - 13 items. `Welcome, My Workspace.` against `Welcome, Nudge.` drives the width
   (253.015625 against 171.921875) and x of the heading wrap and text, and the same text propagates
   into four ancestor nodes of the badge and layout groups. Source: the port hardcoded the name at
   auth.rs:174 and in the sign-up payload at auth.rs:330, where upstream reads public workspace data
   (`SignInUpStandardContent.tsx`). Closed in this pass: the unauthenticated `AuthPage` now fetches
   `getPublicWorkspaceDataByDomain` for its own origin (auth.rs:93 effect, auth.rs:340 helper,
   auth.rs:70 extractor) and renders the resolved name through `welcome_heading` (auth.rs:66,
   auth.rs:202), falling back to `FALLBACK_WORKSPACE_NAME` = `Nudge` (auth.rs:62) only when the
   request fails or the response carries no non-empty `displayName`. The sign-up body now sends the
   same resolved name (auth.rs:373). Measured on the wire, with the request aborted by the capture so
   nothing reached the database: `POST /auth/sign-up` body carries
   `{"email":...,"workspaceDisplayName":"My Workspace",...}` matching the rendered heading
   (rust/parity/ui/welcome-signup-payload-2026-12-01.json, captured with CDP `Fetch.requestPaused`).
3. Layout element mapping - 14 items (14 of the 20 `layout` entries; the other six - the two text
   nodes and the four child rectangles - were name-propagated and went with group 2). The harness
   compares the reference page container
   (`.swdi819`: 1440x900 DIV, `position: static`, `padding: 40px`, `flex: 1 1 0%`, `min-height: auto`)
   against the port's `.auth-card` (440x363 SECTION). The port keeps one extra container level, and
   `.auth-layout` carries the reference geometry (1440x900, padding 40, centered column) with
   `position: relative`, `min-height: 0`, `flex: 0 1 auto` instead of the reference's
   `static`/`auto`/`1 1 0%` - measured in rust/parity/ui/welcome-shell-probe-2026-12-01.json,
   where every downstream rectangle matches to 0.0156px (brand x=696 y=268.484375, badge wrap
   28x28 at x=728 y=316.484375, footer x=620.921875 y=616.5). Open task: either map the harness
   `layout` selector to `.auth-layout` on the port side or flatten the container, and align the
   three page-container properties. The remaining item outside this group is
   `selectors.brand.matchCount` (reference 2 nodes against port 1): the reference repeats the
   `.f5jqen4` fade-in class on two wrappers, so this is a harness selector-map question in
   rust/tools/ui-parity-scenarios.mjs:53, not a rendered-geometry delta.
4. Footer link targets - 2 items. The reference hrefs are `https://twenty.com/privacy-policy` and
   `https://twenty.com/terms`; the port had `/privacy-policy` (auth.rs:287) and `/terms`
   (auth.rs:289). This profile described those as falling through to the wildcard at app.rs:310 and
   rendering `NotFoundPage` (pages.rs:736); that is not what happens on an unauthenticated session -
   navigating to `http://127.0.0.1:3000/privacy-policy` lands back on `/welcome` because the layout
   guard at rust/crates/front-app/src/layout.rs:230 redirects to the auth page before the router
   resolves the wildcard, measured in
   rust/parity/ui/welcome-footer-links-before-2026-12-01.json. Either way the links resolved to
   nothing real, so the port now carries the reference targets verbatim:
   `PRIVACY_POLICY_HREF`/`TERMS_OF_SERVICE_HREF` (auth.rs:63-64) used at auth.rs:315 and
   auth.rs:317 with `target="_blank" rel="noopener noreferrer"`, which the reference also sets
   (rust/parity/ui/welcome-footer-links-after-2026-12-01.json, where both sides match on
   text/href/resolved/target/rel/sameOrigin). Decision record: dropping the two anchors was measured
   at roughly 140 extra flattened-key entries (the whole `footer`/`privacy`/`terms` selector set has
   no counterpart), and the Nudge-branded legal pages do not exist - `nudgecrm.com` answers HTTP 200
   with a 114-byte parking script (`window.location.href="/lander"`) and `docs.nudgecrm.com` is
   NXDOMAIN, so a branded href would be a dead link wearing a real domain. twenty.com is the only
   live legal text, and it is what the reference itself shows. Open task: swap the two consts once a
   self-hosted product page exists; the only Nudge-branded external link in the app is
   `https://docs.nudgecrm.com` at rust/crates/front-app/src/settings.rs:230, which is also unreachable.

Counts after this pass, both sides captured live (reference `twenty-ref` on :3001 read-only, port on
:3027 serving `rust/crates/front-app/dist` from this branch):

| capture | origin | diffs |
| --- | --- | --- |
| baseline (port bundle before the change) | :3023 default name | 57 |
| footer-only re-measure (port bundle, fallback name) | :3027 `127.0.0.1` | 55 |
| name-matched (port bundle, fixture workspace `My Workspace`) | `ws-5dccbgbeh17we2ny6h32xc2lc.localhost:3027` | 15 |
| control (main's bundle, same fixture origin) | `ws-5dccbgbeh17we2ny6h32xc2lc.localhost:3027` | 57 |

Per group, baseline against the name-matched capture: badge letter/width/hue 19 -> 0 (plus brand text
2 -> 0), heading 13 -> 0, layout 20 -> 14, footer href 2 -> 0, brand `matchCount` 1 -> 1. The
group-2 collapse is attributable to the code change and not to the origin: the control run put main's
bundle on the same fixture origin and still measured 57. The 15 residuals are group 3 plus
`matchCount`, i.e. the harness container mapping and no client copy.

Files: baseline rust/parity/ui/welcome-diff.json (untouched, 57), post-change
rust/parity/ui/welcome-name-matched-2026-12-01-{diff,nudge,reference}.{json,png}, fallback-name
capture rust/parity/ui/welcome-public-name-default-2026-12-01-{diff,nudge,reference}.{json,png},
main-bundle control rust/parity/ui/welcome-main-bundle-fixture-origin-2026-12-01-diff.json, footer
before/after rust/parity/ui/welcome-footer-links-{before,after}-2026-12-01.json, per-origin name probe
rust/parity/ui/welcome-workspace-name-probe-2026-12-01.json (three origins rendered Nudge / Drawer
Parity / My Workspace with glyphs N/D/M, and the `M` badge measured
`color(display-p3 0.352 0.111 0.221)` - the reference's own crimson), aborted sign-up payload
rust/parity/ui/welcome-signup-payload-2026-12-01.json. Capture tools:
rust/tools/capture-welcome-footer-links.mjs, rust/tools/capture-welcome-workspace-name.mjs,
rust/tools/capture-welcome-signup-payload.mjs (CDP Fetch interception, password redacted). The
`welcome` scenario still needs `NUDGE_PARITY_ORIGIN` pointed at the port build:
`NUDGE_PARITY_ORIGIN=http://127.0.0.1:3027 node tools/ui-parity-scenarios.mjs --scenario welcome`.

Two open items from this pass. The public-data response also carries `logo`; the port selects
`displayName` only (rust/crates/front-app/src/auth.rs:70) so a workspace with a logo image still gets
the letter badge. And an earlier revision of the sign-up capture failed to intercept the request, so
two real sign-ups landed in the shared parity database: workspaces `0e2cd143-5058-490f-ab12-59feb7dc3a84`
and `09cc6cb9-cc25-4c65-ba14-40b4e7cda9e4`, both named `My Workspace` (users
`parity-footer-1796103795905@nudge.test`, `dbg-1796103833160@nudge.test`), created 2026-12-01
12:43:20 and 12:43:55. They out-rank the previous newest workspace
(`550fdf6b-c140-4663-b427-bc9cfdbe1f29`, `Nudge`, 12:28:06), so the `127.0.0.1` newest-workspace
fallback other lanes use for welcome captures now answers `My Workspace`. Left in place because
deleting shared state is not this lane's call; the rows are also the only proof that the payload name
follows public data, and the aborted-capture file above reproduces that without writing.

### Empty state and aggregates row wired (2026-12-01)

`record_empty_state.rs` and `record_aggregates.rs` are now rendered by the record index and
their `#[allow(dead_code)]` declarations are gone from `rust/crates/front-app/src/main.rs`. The
grid renders `GridEmptyStateView` inside `.record-loading.record-grid-empty-host`
(`rust/crates/front-app/src/record_index.rs:2888`) and the footer renders
`record_table_aggregates` (`rust/crates/front-app/src/record_index.rs:2926`).

Live captures (private clone database, second server instance, real form sign-in):

- reference empty state: `rust/parity/ui/empty-state-reference-empty-2026-12-01.json`
  (`.png` alongside) - the reference workspace has no object with zero records, so the shape
  comes from the opportunities list the reference renders empty, cross-read against
  `/Users/tonminh-mac/Documents/GitHub/twenty-2610` sources;
- reference footer: `rust/parity/ui/empty-state-reference-aggregates-2026-12-01.json` and
  `…-company-2026-12-01.json`;
- Nudge side after the build: `rust/parity/ui/empty-state-nudge-opportunity-2026-12-01.json`
  and `rust/parity/ui/empty-state-nudge-people-2026-12-01.json`.

Measured parity, empty state: 14 nodes against 14, DOM order identical, and every leaf text
byte-identical (`Add your first Opportunity`, `Use our API or add your first Opportunity
manually`, `Add a Opportunity`). **11 of the 14 node pairs show no captured computed-style
difference at all** once class names are excluded (the reference emits linaria hashes such as
`.s15il85r` where the port carries semantic classes); the remaining 3 are geometry: root height
749px against the reference 812px and root width 1220px against 1219px, because the port scroller
sits under a different header/footer stack, plus the content and description columns at
1220px/610px against 1219px/609.5px.

Measured parity, footer: 7 leaf texts against 7 with no missing and no extra leaf, and the copy is
`Calculate`, `Unique of Emails`, `0`, `Empty of Phones`, `100%`, `Earliest of Creation date`,
`3 days ago` - note `Earliest of Creation date`, which corrects the wording in open item 12 above.
Remaining footer leaf differences, all measured after the last bundle rebuild: the Calculate label
computes `position: relative` against the reference `static`
(`crates/front-app/assets/style.css:345`, kept deliberately because the caret is positioned against
it), its text runs compute `text-align: start` against the reference `left` (no visual delta in a
left-to-right locale), and three leaf widths follow the column grid rather than the reference's
measured columns - Calculate 118px against 183px, `Empty of Phones` 104.9px against 93.9px,
`Earliest of Creation date` 71.9px against 60.9px - which is item 9 and item 15. The 8px left inset
the reference puts on the Calculate label now matches
(`crates/front-app/assets/style.css:345`).

Still open in this area, with the code that would have to change:

- the empty-state branch condition uses `has_applied_filters`
  (`rust/crates/front-app/src/record_index.rs:2444`) where upstream keys off the fetched
  `totalCount === 0` (`RecordIndexEmptyState.tsx:43` and `:114`), so a filter that matches nothing
  renders the no-results variant rather than the add-record variant;
- aggregate values are computed over the current page in `record_table_aggregates`
  (`rust/crates/front-app/src/record_aggregates.rs:338`) instead of the server-side
  `useAggregateRecordsForRecordTableColumnFooter` query, so a footer count on a table wider than
  one page will disagree with the reference;
- the caret in `aggregate_footer_cell` (`rust/crates/front-app/src/record_aggregates.rs:374`) is
  static: there is no aggregate-operation menu, no per-column aggregate persistence;
- the loading branch renders a text label (`rust/crates/front-app/src/record_index.rs:2882`) where
  the reference renders skeleton rows;
- `.record-grid-empty-placeholder-moving` reads `--parallax-x`/`--parallax-y`
  (`rust/crates/front-app/assets/empty-states.css:36`) that no code sets, so the pointer parallax is
  inert; (closed by the empty-state-residuals lane below)
- the empty-state root carries no inline `width` attribute, which the reference sets from the
  measured table width. (closed by the empty-state-residuals lane below)

Unit coverage added with the wiring: 12 render tests in `record_empty_state.rs`, 5 in
`record_aggregates.rs`, all asserting on the rendered markup.

### Objects plane text parity reached (2026-12-01)

After the objects-plane-dom and icon-colors lanes, and with the Nudge parity workspace seeded
with the reference record, the rendered grid text matches the reference exactly:
`rust/tools/compare-objects-plane-text.py` reports 19 reference tokens against 19 Nudge tokens,
nothing missing and nothing extra. Captures:
`rust/parity/ui/nudge-people-wire-objects-parity-2026-12-01.json` and
`nudge-people-rows-objects-parity-2026-12-01.png` against
`rust/parity/reference/reference-people-wire-final-2026-12-01.json` and
`reference-people-rows-final-2026-12-01.png`.

The pixel ratio is still 28075 of 269136 pixels (10.4%), which is the theme and shell chrome
rather than the grid content: the remaining pixel delta is the workspace shell, the brand badge
colour token and the toolbar surfaces, tracked by the icon-colors and animation-tokens lanes.

Build note: the front bundle must be built with its own CARGO_TARGET_DIR while other lanes build
the same crates from their own worktrees; the shared target directory serves stale front-ui
artifacts and produces `could not find color in icons` errors that do not exist in the source.

### Objects plane wire diff after the backend surface merge (2026-12-01)

`rust/tools/compare-objects-plane-wire.py` between the fresh captures
(reference-people-wire-final-2026-12-01.json against nudge-people-wire-objects-parity-2026-12-01.json)
shows 10 shared operations, and the reference-only list is the remaining backend surface:

- analytics (TrackAnalytics)
- applications (FindManyApplications)
- connected-accounts (MyConnectedAccounts)
- front-components (FindManyFrontComponents)
- logic-functions (FindManyLogicFunctions)
- navigation-menu-items (FindManyNavigationMenuItems)
- object-metadata (ObjectMetadataItems / findMinimalMetadata shape)
- record-created-by-member (FindOneWorkspaceMember)
- record-form-page-layouts and record-page-layouts (the reference sends both through
  `getPageLayouts(pageLayoutType:)`, Nudge must match that root field)
- record-total-count (AggregatePeople)
- user-exists (CheckUserExists)

### Icon color tokens verified live (2026-12-01)

`rust/tools/capture-icon-colors.mjs` captured the pre-auth design tokens on both sides. The seven
font/blue/red token values are IDENTICAL between the reference and the port; the only textual
difference is zero-padding in the display-p3 serialization (reference `.276`, port `0.276` - the
same colour). The remaining differences in the comparison file are the capture origin and the
grid content (the reference capture signed into a workspace whose grid was empty at capture time).

Note: the tool intermittently fails on the Nudge origin with a localStorage SecurityError before
the page finishes loading (three attempts, then success on a retry); retry the capture when that
happens.

### Backend surface closed (2026-12-01)

The backend-surface lane implemented all twelve reference-only wire operations and the live
probe (rust/parity/backend/after-live-root-probe.json) answers 12/12 with HTTP 200 and no
sample errors on the merged main: trackAnalytics, findManyApplications, myConnectedAccounts,
frontComponents, findManyLogicFunctions, navigationMenuItems, minimalMetadata, objects,
getPageLayouts, checkUserExists, aggregatePeople, findOneWorkspaceMember. The backend GraphQL
surface gap from rust/parity/backend-surface-audit-2026-11-30.md is closed for the operations
the reference front sends on this route.

### Objects-plane shell batch (2026-12-01)

Landed on main in `35066a4` (objects-plane-dom), `0d43f62` (welcome-badge) and `8eb7408`
(backend probe refresh): a mobile nav bar under 768px (rust/crates/front-app/src/layout.rs:196,
rust/crates/front-app/assets/record-table.css:13), the record-title command-menu kebab button,
metadata-driven column widths and object icon rendering (rust/crates/front-app/src/record_index.rs:1876),
the avatar fallback layout and the auth badge `text-align: start` (rust/crates/front-app/src/auth.rs:157).

Open items this batch does not close:

- The desktop grid still renders `32px repeat(count, minmax(160px, 1fr)) 32px`
  (rust/crates/front-app/src/record_index.rs:1876); the metadata widths only feed the
  mobile media query (rust/crates/front-app/assets/record-table.css:184), so the reference
  desktop Name-column width (~294px measured) and the 10.43% pixel baseline stay unaddressed
  until a desktop-width port plus a fresh capture exist.
- The reference tab switcher (Home tab rendered active with the primary colour) still has no
  counterpart in the port (icon-colours lane measurement, 2026-12-01).
- `record_empty_state.rs` and `record_aggregates.rs` are now wired (empty-state lane, main
  2465a3a); 6 residual style pairs are recorded in the empty-state section above.

### Drawer tab switcher (upstream spec, work item for the next wave)

Evidence: `rust/parity/icons/reference-icons-2026-12-01.json` (origin
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, route `/objects/people`) renders the active Home
tab icon at `color(display-p3 .2 .2 .2)` (font primary) inside the navigation drawer; the sweep
carries no inbox/AI icon, so the reference workspace exposes Home + Settings tabs only.

Upstream source (checked out at /Users/tonminh-mac/Documents/GitHub/twenty-2610):
`packages/twenty-front/src/modules/navigation/components/MainNavigationDrawerTabSwitcher.tsx`
(StyledSwitcher :53, render :99), `.../MainNavigationDrawerTab.tsx` (StyledMode :15, icon box 16x16
:71), `.../hooks/useNavigationDrawerTabs.ts` (:47 tab displays), `.../constants/NavigationDrawerModeOrder.ts`
(home, chat, settings), `modules/ui/navigation/states/navigationDrawerTabs.ts` (home|chat|settings),
`navigation-drawer/constants/NavigationDrawerCollapsedButtonSize.ts` (32).

Spec: group `role="group" aria-label="Navigation modes"`; expanded = row, 40px tall
(spacing[10]), 2px gap, 1px bottom border `border.color.light`, centered; collapsed = column,
betweenSiblingsGap, flex-start. Tabs Home (IconHome) / AI (IconComment, permission-gated, absent
on the reference) / Settings (IconSettings). Active: background.transparent.light, font.color.primary,
radius smRound expanded / mdRound collapsed, font md weight medium, 28px tall expanded / 32px
collapsed, padding 0 6px, 4px gap when active+expanded, transitions fast (background, color) and
normal (gap). Inactive: font.color.tertiary, hover background.transparent.lighter, focus-visible
2px outline color.blue offset 1px; disabled (layout edit mode): font.color.light, not-allowed,
tooltip "Finish editing the layout to open Settings".

Nudge gap: the drawer in rust/crates/front-app/src/layout.rs has no tab strip - Settings is a
plain drawer link and the drawer has no active Home state. Port target: a nav-tab state
(home|settings) plus the switcher strip above the drawer items.

#### Drawer tab switcher - branch measurement (feature/drawer-tabs, 2026-12-01)

Before (main build, origin `http://127.0.0.1:3000`, route `/objects/people`, 1440x900,
`parity/ui/drawer-tabs-main-baseline-2026-12-01.json`): no `[role=group][aria-label="Navigation
modes"]` node (`switcherFound=false`, tabs=0), Settings rendered as `<a href="/settings">` inside
the drawer item list (11 drawer link/button nodes).

After (branch build, second read-only server `NODE_PORT=3100` + `NUDGE_FRONTEND_DIST` pointed at
this worktree's `crates/front-app/dist`, `parity/ui/drawer-tabs-nudge-2026-12-01.json`): the strip
renders as the first child of `aside.navigation-drawer` (rust/crates/front-app/src/layout.rs:274),
the plain Settings link is gone (10 drawer nodes), and the active tab follows the route prefix
(`drawer_tab_matches_path`, layout.rs:62): `/objects/people` -> Home `aria-current="true"`,
`/settings` -> Settings `aria-current="true"`
(`parity/ui/drawer-tabs-nudge-settings-2026-12-01.json`).

Capture/diff tooling added: `rust/tools/capture-drawer-tabs.mjs` (authenticated DOM + computed-style
extract, `CAPTURE_COLLAPSE` clicks the reference's "Collapse sidebar" toggle, `CAPTURE_FORCE_DRAWER`
injects a harness-only stylesheet, recorded in the JSON as `harnessOverride`) and
`rust/tools/diff-drawer-tabs.mjs` (compares group/tab/icon/label computed styles, `aria-current`,
parent structure and zoom-normalised rects; writes the diff JSON).

Expanded state, reference `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` vs branch, both 1440x900
light (`parity/ui/drawer-tabs-diff-2026-12-01.json`, diffCount=0 over 19 group keys, 16 tab keys x
2 tabs): group 40px tall, `margin-inline: -8px` + `padding-inline: 8px` full-bleed, 2px gap, 1px
bottom border `--t-border-color-light`; active tab 28px tall, `padding: 0 6px`, 4px gap, radius 4px,
`background: color(display-p3 0 0 0 / 0.039)`, `color: color(display-p3 .2 .2 .2)`, `flex-shrink: 1`;
inactive 28px, radius 4px, `color: color(display-p3 .6 .6 .6)`, gap 0, transparent background; both
`transition: background 0.15s, color 0.15s, gap 0.3s`, 13px/500, icon box 16x16, `stroke="currentColor"`;
Home label measured 36.72px wide (tab 68.72 = 16 icon + 4 gap + 36.72 label + 12 padding), Settings label 0 (collapsed to zero width while inactive).

Collapsed state (`parity/ui/drawer-tabs-collapsed-diff-2026-12-01.json`, diffCount=0 on the key set):
column, `align-items: flex-start`, gap 2px, no bottom border, buttons 32x32, radius 8px, `padding: 0`,
active `gap: 0` + `flex-shrink: 0` reset, labels `width: 0` `overflow: hidden`, same transition string.
The branch build needs a harness override for this measurement (see residual 1) and reports
`rootZoom=1.07692`, so rects are compared after dividing by the captured zoom.

Open items:

1. Collapsed mode is not reachable in the app today. record-table.css:148-151 sets
   `.app-header, .navigation-drawer { display: none }` at `max-width: 768px` and Nudge has no drawer
   collapse toggle, while upstream reaches the 32px column at *desktop* width through the
   "Collapse sidebar" `LightIconButton`
   (`twenty-2610/packages/twenty-front/src/modules/ui/navigation/navigation-drawer/components/NavigationDrawerCollapseButton.tsx:33`).
   The collapsed capture therefore injects
   `.workspace-shell { grid-template-columns: 48px minmax(0,1fr) !important } .navigation-drawer { display: flex !important }`
   (style.css:638-639 already declares that 48px rail with `padding: 12px 6px`, record-table.css:143
   overrides the grid) - recorded in the JSON, not part of the port. Rail width still differs by the
   drawer padding: reference group 40px, branch group 37.78 device px inside the 48px rail.
2. The label reveal is static: `.drawer-tab-label { width: 0 }` -> `.is-active { width: auto }`
   (drawer-tabs.css:74-86) with a `width` transition that browsers do not interpolate from 0 to
   `auto`, so the active label snaps instead of tweening like framer-motion in
   `MainNavigationDrawerTab.tsx:49`.
3. Collapsed tabs are wrapped in `div.t-tooltip-trigger` (the port's Tooltip needs a trigger element),
   so in that state the buttons are not direct children of the group as they are in the reference
   (`parentIsGroup=false`); expanded mode has no wrapper and matches.
4. Nothing sets the disabled state: the `[aria-disabled="true"]` rules exist (drawer-tabs.css:59-62)
   but Nudge has no layout-edit mode signal to drive them or the "Finish editing the layout to open
   Settings" tooltip.
5. Only Home and Settings render. Upstream `NavigationDrawerModeOrder.ts` is home, chat, settings and
   the AI tab is permission-gated; the reference workspace exposes 2 tabs and Nudge has no chat surface.
6. `--t-zoom: 1.0769` at `max-width: 768px` (record-table.css:7-11) scales every branch rect at that
   width; any future pixel comparison of the narrow rail must divide by the captured `rootZoom`.

### Animation worklist scope correction (2026-12-01)

The "53 missing keyframes" list in `rust/parity/ui/transition-keyframe-audit-2026-11-30.md`
came from a scan that included `packages/twenty-website` (the marketing site). Re-checked each
name against the CRM packages only (`twenty-front`, `twenty-ui`, `twenty-shared`,
`twenty-emails`) as an `@keyframes <name>` definition: **0 of 53 are defined anywhere in the
app packages** - every name
(activityRowAppear, aiStepAppear, chatBubbleRise, kanbanCardAppear, workflowNodeAppear, ...)
resolves to `packages/twenty-website/**` only. Nudge ports the CRM app, so that list is out of
scope and must not be ported. The remaining real animation work was the token-level gap that
this paragraph took as given ("upstream interaction transitions cluster at 0.14s-0.2s plain
`ease`") - that clustering is itself a `twenty-website` artifact, corrected by the measurement
in the "Live motion-token measurement (2026-12-01, animation-tokens lane)" section below -
plus per-component verified motion on the objects plane, measurable against the live reference
app.

### Settings plane (reference capture salvaged from the interrupted lane, 2026-12-01)

The settings lane failed before writing Rust code; its measurements were salvaged on branch
`feature/settings-plane` (`e17e6aa`): `rust/parity/settings/reference-nav.json`,
`reference-pages.json`, `reference-sidebar-rows.json`, plus the two capture tools. The nudge-side
captures (`nudge-nav.json`, `nudge-pages.json`) are EMPTY - the SPA had not mounted when they
were taken; a re-run needs an authenticated mount wait like the icon capture guard.

Measured reference settings sidebar (from reference-sidebar-rows.json, y = row top):

| Group header (11.05px / 600) | Items (13px / 500) -> route |
| --- | --- |
| User (y=59) | Profile -> /settings/profile, Experience -> /settings/experience |
| Workspace (y=176) | General -> /settings/general, Data model -> /settings/objects, Layout -> /settings/layout, Members -> /settings/members, Developers -> /settings/developers, Apps -> /settings/applications, AI -> /settings/ai, Communication -> /settings/communications |
| Other (y=511) | Community -> /settings/community |
| Documentation (y=581) | (link row) |
| Logout (y=618) | (action row) |

Nudge today shows a flat drawer list (Settings, Experience, Data model, Members, Roles, API keys,
General) - no User/Workspace/Other grouping, no Documentation/Logout rows, and the reference
routes layout/developers/applications/ai/communications/community/profiles pages do not exist yet.
Open task for the next settings lane: port the grouped settings navigation to this measured
structure, then the profile page against the reference DOM, then the remaining leaves one by one
with captures per page.

### Missed-lane audit (2026-12-01)

Every local branch not reachable from main was audited against `git cherry` plus a symbol search:

- `research/permissions` (`0409e00`): patch-equivalent content already on main - nothing to do.
- `feature/bulk-record-events-rate-limit` (`8f12ed8`): SUPERSEDED duplicate. Main already ships the
  same webhook admission feature under different code (`admit_record_events`,
  `slice_admitted_events`, `admit_webhook_event`, `QueuedWebhookJob::with_rate_limit_admission` in
  rust/crates/server/src/webhook/{service,queue}.rs). Do not merge; the branch stays on origin as
  history.
- `feature/file-attachment-hardening-gpt` (`a7b2ccb`, a finished Qoder session; the name carries the old
  gpt suffix only): unmerged work - file deletion
  lifecycle (`record_files_for_deletion`, `soft_delete_record_files`, `files_for_record` in
  query/runner/files_field_sync.rs), upload hardening (file/upload.rs +685), auth middleware (+215)
  and graphql entry (+194). A merge against current main conflicts across 10+ files (auth,
  permissions, graphql entry all evolved); a replay lane must rebase it commit by commit
  (`6f7a7fa`, `a7b2ccb`) and gate each step.
- `feature/kanban-hardening-gpt` (`4deec9a`, a finished Qoder session; the name carries the old gpt
  suffix only): parallel older implementation - write guards for uneditable
  fields (`reject_uneditable_field_rows`, `row_uneditable_field_access_filter` in
  query/runner/{mutation,rls}.rs), bulk private-view mutation guards and the
  `verify-kanban-browser.mjs` tool. Merge attempt re-run 2026-12-01 evening: 44 conflict hunks; the
  server half duplicates guards main already implements under newer names
  (`row_locked_field_filter`/`assert_locked_fields_were_unlocked`), and the frontend half is the
  older kanban/records architecture (`RecordGroupPageState` map, `load_record_group_page_cancellable`,
  REPLACE_VIEW_* mutations) that main replaced with the upstream-contract version
  (`KanbanGroupPage`/`load_kanban_group_pages`, run_view_child_swap). Merging would revert verified
  newer code; the specific behaviors need a replay lane, not a merge.
## Live settings-plane measurement (2026-12-01)

Reference is the read-only Twenty 2.61.0 container at http://127.0.0.1:3001. Nudge side is the
settings-plane worktree bundle served by a second read-only `nudge-server` on :3100 pointed at
this worktree's `crates/front-app/dist` via `NUDGE_FRONTEND_DIST`, sharing the existing
`/tmp/nudge-server.env` signing key and the `nudge_ui_parity` database. No rows were seeded,
dropped, or written; only `GET /metadata`/`POST /graphql` reads and an ordinary probe sign-in
were exercised. The capture harness is `rust/tools/capture-nudge-settings.mjs` (boot-aware:
it waits on `.settings-nav-item` before extracting, because the debug wasm needs ~25 s to
compile before it hydrates).

Capture artifacts:

- `rust/parity/settings/reference-nav.json`, `reference-sidebar-rows.json`,
  `reference-pages.json` — reference sidebar rows in DOM order plus per-route headings/copy.
- `rust/parity/settings/nudge-nav.json`, `nudge-pages.json` — live Nudge render of the ported
  nav (grouped) and the per-route section headings.

### Measured difference inventory (before this lane)

Nudge shipped a flat, un-grouped settings nav with seven sections. The reference groups twelve
nav entries under three headers and uses different pathnames, labels, and icons. Captured deltas:

- Grouping: reference wraps entries in `User` / `Workspace` / `Other` headers; Nudge rendered a
  flat list under a single "Settings" heading.
- Routes: reference uses `/settings/objects`, `/settings/applications`, `/settings/communications`,
  `/settings/api-keys`-as-`/settings/developers`; Nudge pointed at older `/settings/*` paths.
- Labels: reference says "Data model", "Apps", "AI", "Communication"; Nudge used "Objects",
  "Applications", and had no AI/Communication entries.
- Icons: reference per-entry Tabler glyphs (user-circle, color-swatch, settings-2, hierarchy,
  app-window, users, code, apps, sparkles, message-circle, lock).
- Profile: reference renders Picture / Name / Email / Two Factor Authentication / Change Password /
  Devices sections; Nudge rendered a flat list of current-user fields with no sectioning.

### Ported in this lane

- Navigation data model — `SettingsGroup` and the 12-variant `SettingsSection` with `label`,
  `route`, `group`, `nav_order`, `nav_icon`, `access_rule`:
  `crates/front-core/src/access_context.rs:153`, `:172`, `:220`, `:237`, `:254`, `:269`,
  `:286`, `:303`. Unit tests assert the reference order, routes, groups, and icon names.
- Grouped nav render (inline reactive map over `settings_nav_groups`) —
  `crates/front-app/src/settings.rs:59`, `:81`, `:119`.
- Sectioned profile DOM with reference copy — `crates/front-app/src/settings.rs:276`
  (`profile_field` helper at `:267`).
- Content dispatch — `crates/front-app/src/settings.rs:250`; nav + profile stylesheet block in
  `crates/front-app/assets/style.css`.

### Live render observation

With the probe token (`probe@local.test`, which lacks `PROFILE_INFORMATION`, `Ai`, and
`CONNECTED_ACCOUNTS`), the running bundle renders the grouped nav (19 nav items, three group
headers) and the section headings General / Members / Data model / Experience. `/settings` and
`/settings/profile` resolve to `/settings/experience`, i.e. the permission gate in
`crates/front-app/src/settings.rs:49` hides Profile for a user without the grant — this matches
upstream gating, but means the Profile page DOM and the AI/Communication nav entries were not
exercised live by the probe token.

### Open tasks (not done in this lane)

- Profile page live capture: render `/settings/profile` end-to-end (Picture upload/remove, Name
  save, Email readonly, 2FA link, Change Password, Devices) with a token that carries
  `PROFILE_INFORMATION`; currently only unit-tested. Blocker: obtaining a full-permission token
  without provisioning rows in `nudge_ui_parity`.
- Section content leaves still route to placeholders — `crates/front-app/src/settings.rs:254`
  sends General, Layout, Members, Developers, Apps, AI, Communication, Community, Roles to
  `UnavailableSettings` (`crates/front-app/src/settings.rs:472`); reference has full editors for
  these. No content was ported beyond the shell headings.
- Profile write-behind actions unwired — the Picture/Name/Change-Password/2FA controls in
  `crates/front-app/src/settings.rs:276` are display-only; no GraphQL mutations are attached.
- Documentation link target `https://docs.nudgecrm.com` in `crates/front-app/src/settings.rs:119`
  is a placeholder and needs the real docs URL.
- Roles (`/settings/roles`) is kept routable in the model but intentionally omitted from the nav
  (reference exposes it under a different workspace-role surface) — `crates/front-core/src/access_context.rs:269`
  returns `nav_order = None` for Roles.
- Icon parity for the entries the probe cannot see (Profile user-circle, AI sparkles, Communication
  message-circle, Roles lock) is asserted only in unit tests, not yet captured live.

### Desktop grid geometry port (feature/desktop-pixel lane, 2026-12-01)

Closes the first open item of the "Objects-plane shell batch" section above. Fresh captures at
the same viewport: reference `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only) versus
the port served from this worktree on `:3101` via `NODE_PORT` + `NUDGE_FRONTEND_DIST` (the
`:3000` bundle predates `35066a4` and renders desktop tracks at mobile widths, so no mobile
number in this section comes from `:3000`).

Measurement tool: `rust/tools/measure-objects-plane-geometry.mjs` (CDP, form sign-in,
per-element rects, computed grid strings, `dom.bodyText`). Captures:

- reference desktop 1440x700: `/tmp/geometry-ref-desktop-after.json`, `/tmp/geometry-ref-desktop-after.png`
- reference mobile 756x156: `/tmp/geometry-ref-mobile-after.json`, `/tmp/geometry-ref-mobile-after.png`
- port desktop before (main `4fce0e9`): `/tmp/geometry-nudge-main-desktop.json`, `/tmp/geometry-nudge-main-desktop.png`
- port desktop after: `/tmp/geometry-nudge-desktop-after.json`, `/tmp/geometry-nudge-desktop-after.png`
- port mobile before/after: `/tmp/geometry-nudge-main-mobile.*`, `/tmp/geometry-nudge-mobile-after.*`

Measured reference desktop geometry — the previously recorded "~294px Name column" does not
reproduce: drag 12px, checkbox 28px, Name 210px, seven trailing fields 150px each, add-column
32px, empty fill 8px (row 1340px wide); header row y=88 h=33; row pitch 33; aggregates y=186
h=32; toolbar band 48..88. The metadata DB already carries these widths (the `person` INDEX
view seeds name 210 and 150 for the rest, `crates/server/src/standard_objects.rs`); they were
only ever consumed by the mobile media query.

Ported in this lane:

- `--record-columns` is metadata-driven on desktop: `12px 28px {widths} 32px minmax(0, 1fr)`
  plus companion `--record-field-tracks` / `--record-add-new-width` vars
  (`crates/front-app/src/record_index.rs:1885`).
- A `cell-drag` span precedes the checkbox cell in the head and in rows
  (`record_index.rs:616`, `record_index.rs:686`). This also repairs the mobile track mapping:
  with the checkbox hidden, Name now receives the clamp track (measured 12.92 / 280 / 161.53
  at 756x156, reference 12.9 / 280 / 161.5) instead of the 12px drag track it grabbed before.
- `ROW_HEIGHT` 32 → 33 (`record_index.rs:153`), `.record-table-head` / `.record-table-row`
  height 33 and the reference 1px right border on row cells
  (`crates/front-app/assets/record-table.css:141`, `record-table.css:145`).
- The aggregates row keeps column alignment through a 40px leading track
  (`record-table.css:150`) instead of editing `record_aggregates.rs` (owned elsewhere).
- Add-new row geometry `40px + Name track` so the label lands at x=260 (reference 261) on
  desktop and at the zoomed 40px mark on mobile (`record-table.css:84`, `record-table.css:99`).
- Desktop band merge: at ≥769px the record header (icon, title, kebab) is absolutely placed
  into the app-bar band and the toolbar is 40px tall, moving the grid header from y=151 to
  y=88 (`record-table.css:154`, `crates/front-app/assets/parity-cells.css:6`).
- Filter/Sort `data-active` follows the popover state instead of the applied state
  (`record_index.rs:2774`, `record_index.rs:2777`); the reference renders both plain while a
  filter is applied (`/tmp/geometry-ref-desktop-after.png`).

Pixel comparison (`rust/tools/compare-objects-plane-pixels.py`, tolerance 8, same-size pairs):

- desktop 1440x700: 56 618/1 008 000 = 5.62 % before → 44 581/1 008 000 = 4.42 % after
  (`/tmp/pixel-desktop-before.json`, `/tmp/pixel-desktop-final.json`).
- mobile 756x156: 14 746/117 936 = 12.50 % before → 12 768/117 936 = 10.83 % after
  (`/tmp/pixel-mobile-before.json`, `/tmp/pixel-mobile-final.json`). The historical 10.43 %
  figure (28 096/269 136) is a 756x356 pair against the stale `:3000` bundle and is not
  comparable to these numbers.
- region breakdown of the final desktop pair (`rust/tools/compare-objects-plane-regions.py`,
  `/tmp/regions-desktop-final.json`): app-bar band 6.59 %, toolbar band 7.34 %, grid head
  14.82 %, row 1 15.27 %, add-new 5.09 %, aggregates 8.09 %, body 2.22 %; columns: left
  chrome 25.17 %, drag+checkbox 10.23 %, Name 9.73 %, Emails 9.95 %, Created by 6.67 %,
  Company 6.41 %, Phones 8.05 %, Creation date 10.88 %, Job title 5.78 %, right edge 7.37 %.

Text comparison (`rust/tools/compare-objects-plane-text.py` over the two desktop JSONs): every
grid token matches; the residual tokens are shell chrome — reference `M / My Workspace / Home /
Opened` versus port `N / Nudge workspace / Search / ⌘ K / Getting started / Companies /
Dashboards / Notes / Opportunities / Tasks / Automations / Workflows / Agents / Create new`.

`cbf2a2a` experiment evaluated against these captures: adopted the 33px row pitch, the 33px
head/row height, the 16px fallback icons and the row-cell right border; rejected the blanket
`data-active` removal (the active style is correct while a popover is open, so the binding was
rewired instead), the `layout.rs` mobile-nav changes (file owned elsewhere) and the mobile-nav
pill/dvh restyle (not measurable from this lane). The experiment's scrollbar rules were not
adopted.

Open tasks (not done in this lane):

- Grid head and row 1 still sit at ~15 % of their bands (`/tmp/regions-desktop-final.json`):
  head icon glyphs/colour and the Bob Diaz chip rendering, not geometry — geometry now matches
  within 1px (`/tmp/geometry-nudge-desktop-after.json` versus `/tmp/geometry-ref-desktop-after.json`).
- App-bar content (workspace switcher label, search control, drawer nav list, avatar cluster)
  diverges from the reference band; owned by `crates/front-app/src/layout.rs`.
- The desktop kebab sits left of the app-bar action cluster (≈x 1288) instead of the
  reference right-most x≈1414, because the port's app bar renders its own actions there
  (`crates/front-app/assets/record-table.css:155`).
- `crates/front-app/assets/style.css:332` still carries the pre-port fallback
  `32px 210px 150px 32px` for the no-metadata first paint (file owned elsewhere).
- The reference rows are 1340px wide (8px last-empty fill) versus the port's 1332px
  (`/tmp/geometry-ref-desktop-after.json` `headRow.w`); the fill minimum is not reproduced.
- Mobile nav pill band and the `100dvh` item from the experiment remain unassessed.
### Leaf content parity (settings-leaves lane, 2026-12-01)

Reference is the read-only Twenty 2.61.0 at
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` — the minted token is bound to that
`.localhost` origin, `127.0.0.1:3001` answers but does not carry the session. Nudge side is a
second read-only `nudge-server` on `:3077` with `NUDGE_FRONTEND_DIST` pointed at this worktree's
`crates/front-app/dist`, sharing `/tmp/nudge-server.env` and the `nudge_ui_parity` database.
Only reads were exercised: one probe sign-in per origin, `POST /graphql { currentUser }`,
`GET /metadata`. No row was seeded, updated, or dropped, on either database.

Harnesses added in this lane:

- `rust/tools/capture-settings-leaf.mjs` — headless Chrome at 1440x900, waits on
  `.settings-nav-item` (the debug wasm needs ~25 s to hydrate), locates the leaf by computed
  `maxWidth === 760px`, and emits `headerBand`, `topBars`, `containerStyle`, `leafModel`
  (kind / text / href / inputType + rect + 14 computed styles), `outline` (ancestors to depth 5),
  `cssVars`, `bodyText`, and a PNG per route.
- `rust/tools/diff-settings-leaf.mjs` — pairs nodes on `kind::text::href::inputType`, normalises
  every box to the container's left edge, and reports `container`, `missing`, `extra` and
  per-node style/geometry deltas at 6 px position / 12 px size thresholds.

Artifacts: `rust/parity/settings/leaf/` — `reference-settings-{profile,community,developers,
experience,layout,general,members,apps,data-model,profile-two-factor-authentication-TOTP}` and
`nudge-settings-{profile,community,developers,experience}` (`.json` + `.png`), plus
`leaf-diff.md` / `leaf-diff.json`.

Measured per section (reference leaf nodes versus Nudge leaf nodes):

| Route | Reference | Nudge | Style deltas | Content still missing |
| --- | --- | --- | --- | --- |
| `/settings/developers` | 16 | 17 | 1 | API-key table rows |
| `/settings/community` | 24 | 14 | 4 | lab switches |
| `/settings/profile` | 300 | 30 | 3 | Devices rows, mutations |
| `/settings/experience` | 49 | 49 | 48 | Calendar start-day value; every style delta is shell or UA (see "Experience leaf residuals") |

The remaining reference routes were probed for the smallest content target:
`/settings/general` 15 nodes, `/settings/members` 15, `/settings/profile/two-factor-authentication/TOTP`
13, `/settings/layout` 17, and `/settings/apps` and `/settings/data-model` both land on the same
277-node page, so neither is a small section.

Ported in this lane, all in `crates/front-app/src/settings.rs` unless noted:

- Developers leaf — hero card `:716`, tab bar `:696` over the `DEVELOPERS_TABS` table `:688`,
  sections `:755`. The tab bar renders as a sibling of the leaf (`:269`), not inside it, because
  the reference centres it in the content column: reference tabs measured at y 48..88 spanning
  x 233..1428 with the label row centred, and the 760 px container starting at y 88.
- Cover art `crates/front-app/assets/settings-developers-cover-light.png` and
  `-dark.png` (from Twenty 2.61.0 `modules/settings/developers/assets/cover-{light,dark}.png`),
  copied by trunk from `crates/front-app/index.html:76-80`; the scheme swap is CSS-only
  (`assets/settings-leaf.css`, `.dark` on the document element set by `src/app.rs:236`).
- Profile leaf — seven sections: Picture `:343`, Name, Email, Two Factor Authentication `:409`,
  Change Password `:429`, Devices `:435`, Danger zone `:439`, values bound through
  `profile_field` `:308`.
- Community leaf `:610`; the 2FA and link cards now sit inside `.settings-card-shell` so the
  border radius is on the wrapper, matching the reference's 1 px gray5 border + 16 px radius.
- `crates/front-app/assets/settings-leaf.css` (linked at `index.html:85`) holds the leaf rules —
  page header, breadcrumb, section header, cards, tabs, pickers, table header, hero; the dead
  `.profile-*` and `.settings-content` blocks were deleted from `assets/style.css`.

After the Developers port, every leaf node sits at the reference y plus a constant 48 px and the
leaf's internal rhythm matches node for node: 24 px container padding, 32 px section gap, 150 px
cover inside a 152 px card, 24 px tab-content padding, 40 px gap between the tab sections, 32 px
picker fields, 308 px wide, 32 px table header cells at `0 8px` padding.

Open items, each with the constraint that blocks it:

1. Devices rows — the reference Profile page renders 158 `Chrome on macOS` labels and 184 buttons
   from the metadata root query `currentUserSessions` (the earlier `deviceSessions` name in this doc
   was wrong — see "Settings fixtures close-out"). No server file registers that field, so the leaf
   renders the section shell until the op lands; the rows, labels and geometry are ported.
2. Set- versus Change-Password copy — upstream picks the label from `currentUser.hasPassword`
   (`twenty-front/src/modules/settings/profile/components/SetOrChangePassword.tsx`); our GraphQL
   layer resolves an unknown selection to `null` (proved with a bogus field), so `:429` always
   says "Change Password".
3. Profile controls are display-only — Upload / Remove / Save / Edit / Delete in `:343`-`:439`
   carry no GraphQL mutation.
4. Name fields render empty because of the fixture, not the binding: the live local `currentUser`
   returns `firstName: ""`, `lastName: ""` while the reference probe is "Parity Probe". A named
   local user means writing a row, which this lane did not do.
5. Experience leaf — ported in the `feature/settings-experience` lane and closed out on
   `feature/settings-experience-2` (see "Experience leaf port" and "Experience leaf residuals"):
   49 of 49 reference leaf nodes captured, container delta `{}`, and every remaining style delta
   traced to the shell or to a UA default. Remaining open constraints are wiring-only —
   `updateWorkspaceMemberSettings` persists `locale`, `defaultAvatarUrl`, `inboxNotificationLevel` and
   `isInboxNotificationPreviewEnabled` (`crates/server/src/metadata/api/roles.rs:1503`, `:1509`), so
   Scale and the five Formats fields render reference copy with no server mutation behind them.
   Upstream additionally writes `openRecordIn` through that same mutation
   (`useOpenRecordInPreference.ts:22-27`); the column is not in this repo's whitelist, so the
   Navigation card's radios are reactive client-side only and reset on reload — persisting them is a
   server-side task, not a leaf one. The live Calendar start-day value is the one measured content
   delta.
6. Community lab switches — `Inbox` and `New REST Metadata API Format` (4 nodes) need a
   lab-metadata API; `:610`.
7. Nav gating deviations — `crates/front-core/src/access_context.rs:312` gates AI on
   `PermissionFlag::Ai` (wire `"AI"`, `:453`) where upstream uses `AI_SETTINGS` (`:452`);
   `:313` gates Communication on `CONNECTED_ACCOUNTS` where upstream uses `WORKSPACE`; `:314`
   leaves Community ungated where upstream gates it on `WORKSPACE`
   (`useSettingsNavigationItems.tsx:100`, `:158`, `:175`).
8. Nav entries absent — Apps preferences (`CONNECTED_ACCOUNTS`), Billing (billing enabled +
   `WORKSPACE`), Admin Panel (`canImpersonate` / `canAccessFullAdminPanel`), Support (FrontChat
   configured), and the `Logs` toggle the reference shows in the nav footer.
9. Documentation target `:230` is still the `docs.nudgecrm.com` placeholder.
10. The hero play button opens the Vimeo id in a new tab (`API_DEMO_VIDEO_URL` `:713`); upstream
    opens `SettingsCustomizeVideoModal` with a "Walkthrough" tab (`IconSparkle2`, vimeoId
    `1217967646`) — that modal subsystem is not ported.
11. Shell offsets belong to other lanes: the +48 px vertical shift from the global app header and
    the settings rail rendered 220 + 220 px where the reference renders 221 px, which moves every
    leaf ~110 px right. `layout.rs` was not touched here.
12. Radius deltas of 16 px → 32 px on cards, buttons, and inputs are the squircle policy —
    `SQUIRCLE_DOUBLING` in `crates/front-ui/src/components/theme.rs:8-15` under
    `@supports (corner-shape: squircle)` — not a rendering defect. On the Experience leaf part of
    what looked like this was a wrong token choice, not policy: Twenty rounds the appearance tiles
    and the field triggers with `borderRadius.md`, and those rules now use `md`
    (`crates/front-app/assets/settings-leaf.css:434`, `:447`, `:456`, `:496`, `:626`), which removed
    them from the delta list.
13. Extractor artifacts rather than defects: our `<button>` labels are text children where
    upstream wraps them in a label span (the "Launch" missing/extra pair), the reference's
    `gap: normal` on outline buttons against our 4 px icon gap (2 px of width), and the picker
    value box 250 px versus 244 px.

### Experience leaf port (feature/settings-experience, 2026-12-01)

Commits `82474f7` (port) and `b7d1ffb` (final capture) merged into main as `19de5dc`/`56244b3`;
branch tip `feature/settings-experience` = `b7d1ffb`. `ExperienceSettings`
(`crates/front-app/src/settings.rs:1282`) renders the four reference sections. The capture reused
the settings-leaf harness against a second read-only server (fresh `trunk` bundle, `NUDGE_FRONTEND_DIST`,
own DB from `/tmp/nudge-server.env`, no writes); the committed `rust/parity/settings/leaf/leaf-diff.md`
reads reference 49 / nudge 49, container delta `{}`.

- Appearance (`:1298`) — `APPEARANCE_MODES` light / dark / system tiles plus the disabled
  enterprise card `EnterpriseChoice` (`:1135`): radio value `Salesfarce`, badge "Enterprise only"
  (`:532`). Theme switching is local and real — a selection writes `nudge.theme` and flips the
  `RwSignal<Scheme>`; "System settings" clears the key and defers to `prefers-color-scheme`. CSS in
  `crates/front-app/assets/settings-leaf.css:421-605`.
- Interface (`:1316`), Navigation (`:1322`) and Formats (`:1328`) render reference copy with values
  derived from the live `currentUser` plus Intl detection (`detect_calendar_start_day` `:1040`,
  `calendar_start_day_text` `:789`); none of these fields has a server mutation, so they stay
  display-only apart from the client-side Navigation selection described below.
- `salesfarce_is_only_the_enterprise_card` (`:1915`) locks the enterprise card as non-selectable
  copy; at merge `nudge-front-app` was 221/221 host tests with `cargo check` and
  `cargo clippy -- -D warnings` warning-free.

### Experience leaf residuals (settings-experience-2 lane, 2026-12-01)

Follow-up on `feature/settings-experience-2` (branched from `56244b3` after the first branch merged;
`81b9026` style residuals, then the record-open wiring and this re-measure). The node pair count is
unchanged — reference 49 / nudge 49, container delta `{}`, 48 nodes with a delta — but the measured
property deltas fell from 76 (the `b7d1ffb` capture) to 55: all 5 corner-radius, 4 width, 2 padding
and 1 height deltas are gone, colour went 6 → 1, and the four appearance radios lost their `y` delta
(48 → 44) now that the hidden input sits at the document origin as it does upstream. Re-captured the
same way (release `trunk` bundle from this worktree served by a second read-only `nudge-server` on
`NODE_PORT` 3130 with `NUDGE_FRONTEND_DIST`, token minted with `tools/nudge-token.py`, reference
capture from `b7d1ffb`), artifacts `rust/parity/settings/leaf/nudge-settings-experience.{json,png}`
plus the regenerated `leaf-diff.{md,json}`.

Grouped by property, every delta has a cause outside the leaf's own rules:

- 42 nodes: `y` only, uniformly +48 px — the global app-header band, open item 11 (`layout.rs`, not
  owned here).
- 3 nodes: `fontSize` + `left` — the three enabled appearance radios. Both are 1 × 1 px,
  `opacity: 0` inputs, invisible by design. `fontSize` is 13.3333 px in the reference versus 13 px
  here because Twenty's `reset.scss:12` resets `font` on `button` only while this repo's
  `crates/front-app/assets/style.css:18` also resets `input`, so ours inherit the leaf's 13 px token;
  `left` is the −110 px rail offset of open item 11 (both bounding rects are at document `x = 0`, the
  extractor normalises against the container, which sits 110 px further right on our shell).
- 1 node: `color` + `fontSize` + `left` — the disabled Salesfarce radio, same inherited-reset
  difference; the reference keeps the UA black because its reset leaves inputs alone.
- 2 nodes: `fontSize` + `y` — the `SIDE_PANEL` / `RECORD_PAGE` radios, same two causes.
- 1 missing/extra pair: `System settings · Sunday` versus `Monday`. Server data, not a layout
  defect: the reference user's `calendarStartDay` is `7` (`CalendarStartDay.SYSTEM` — the earlier
  "reference user has null" note in this section was measured wrong), ours is the hard-coded literal
  `"MONDAY"` at `crates/server/src/metadata/api/handlers.rs:1934`. Both wire forms and the
  `System settings · <day>` branch are closed client-side in "Settings fixtures close-out".

Fixed this round, all inside the owned files: the tiles, previews, segments, inner content box and
field triggers use `borderRadius.md` as Twenty does instead of `lg`
(`settings-leaf.css:434`, `:447`, `:456-477`, `:496`, `:626`), the hover growth is rescoped to
`.appearance-tile:hover .appearance-content` (`:515-520`), both reduced-motion blocks are in
(`:544-549`, `:818-822`), the badge carries `#fff` and Arial 700 / 11 px (`:588-605`), and the
record-open rows now follow the reference card semantics — `overflow: hidden` root, per-row
`padding: var(--t-spacing-4)`, `:not(:last-child)` border, and an overlay `<label>` that owns the row
click (`:658-700`).

Wiring: `NavigationFields` (`settings.rs:1229-1258`) keeps the selection in a local
`RwSignal<Option<String>>` that falls back to the `currentUser.openRecordIn` wire value, and
`RecordOpenRow` (`:1159`) renders a real `<input type="radio" name="open-record-in-preference">`
wired through `on_select`, with the row overlay label bound to it. The appearance tiles were already
wired the same way. The one behavioural gap is persistence: upstream writes `openRecordIn` through
`updateWorkspaceMemberSettings` (`useOpenRecordInPreference.ts:22-27`), while this repo's handler
whitelists only `locale`, `defaultAvatarUrl`, `inboxNotificationLevel` and
`isInboxNotificationPreviewEnabled` (`crates/server/src/metadata/api/roles.rs:1503`, `:1509`), so a
click here is reactive in the page and resets on reload until the server accepts the column — a
server-side task outside this leaf.

### Experience leaf interaction check (browser, 2026-12-01)

Driven over CDP against the lane bundle (Chrome for Testing at 1440 × 900, real
`Input.dispatchMouseEvent` clicks, no `el.click()` shortcuts), evidence
`rust/parity/settings/leaf/experience-after-clicks.png` and `experience-dark.png`:

- Theme switching is real and local. Dark: `<html class>` flips `light` → `dark`, `nudge.theme`
  becomes `"dark"`, the `html` background moves `p3 1 1 1` → `p3 0.09 0.09 0.09`, the Dark tile's
  `.appearance-check` goes opacity 0/hidden → 1/visible and the previously checked tile's check
  hides. Light writes `"light"`; System removes the `nudge.theme` key and defers to
  `prefers-color-scheme`. The check indicator always tracks the actually-checked input, including
  after a reload. Zero network requests in all three clicks.
- The tile swatches are static previews, as upstream: clicking Dark leaves `.appearance-segment-light`
  at `p3 0.945` and `.appearance-segment-dark` at `p3 0.114` untouched.
- The Salesfarce card no-ops: `disabled = true`, `checked = false`, `cursor: not-allowed` on the
  label/tile/caption, and `elementFromPoint` at the tile centre resolves to `.appearance-content`, so
  the click does reach the control. Selection pattern stays `[false, false, true, false]` and no
  request fires. Like the reference, this tile ships no `.appearance-check` node.
- Record-open: clicking the second row moves `checked`, flips `data-checked`, fills the radio
  (`rgba(0, 0, 0, 0)` → `p3 0.276 0.384 0.837`, `scale(0.95)` → `scale(1.05)`, 1 px border → none) and
  reveals the 6 px dot. The URL, the DOM and the page state are unchanged and the netlog around the
  click is empty. The row itself has no selected styling — the tint measured right after the click is
  the hover background (reproducible by hovering the unselected row), matching the ported card
  semantics.
- Geometry: `.appearance-content` 56 px → 61 px and 20 px → 22 px under
  `@media (hover: hover)` with the ported transition; `.appearance-tile` radius 16 px;
  `.appearance-check` 20 × 20 px, radius 100 %, `p3 0.276 0.384 0.837`; `.appearance-badge` radius
  3 px, `rgb(227, 147, 33)` on `rgb(255, 255, 255)`, Arial 700 / 11 px, `0 6px` padding, 20 px tall.

Two observations outside this leaf's files: `<body>` keeps `rgb(252, 252, 252)` in dark mode and is
only covered by `.workspace-shell` (theming lives in `crates/front-ui/src/components/theme.rs`, not
`settings.rs`), and the badge pins `font-family: Arial` (`settings-leaf.css:600`) instead of the
`--t-font` stack the rest of the page inherits — the extractor does not compare `fontFamily`, so
neither is covered by the current diff and both need a reference-side computed-style capture before
they can be called parity or defect.

### Settings fixtures close-out (feature/settings-fixtures lane, 2026-12-01)

Scope: the two items left open by the experience lane — the Calendar start-day row and the Profile
Devices block. Everything below is in `crates/front-app/src/settings.rs`,
`crates/front-app/assets/settings-leaf.css`, `tools/capture-settings-leaf.mjs`,
`tools/diff-settings-leaf.mjs` and this file.

Measurement setup. Reference `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only: GET plus two
introspection-shaped queries, no writes); the lane bundle is a debug `trunk build` of this worktree
served by a second `nudge-server` on `NODE_PORT` 3055 with `NUDGE_FRONTEND_DIST`, token minted by
`tools/nudge-token.py` against that origin. `tools/capture-settings-leaf.mjs` gained `LEAF_MAX_NODES`
(default unchanged at 300); the reference Profile leaf needs 900 and yields 586 nodes. That matters
for reading the history: the previous "39 missing / 11 extra" profile numbers were the 300-node cap,
not DOM gaps. Artifacts: `parity/settings/leaf/{reference,nudge}-settings-profile.{json,png}` (586 /
34), `-settings-experience` (49 / 49), `-settings-developers` (16 / 18), `-settings-community`
(24 / 14), the regenerated `leaf-diff.{md,json}`, plus
`experience-calendar-wire-value.png` and `experience-calendar-system-branch.png`.

Wire facts, all measured live in this session:

- `currentUser.workspaceMember.calendarStartDay` is `7` on the reference, i.e.
  `CalendarStartDay.SYSTEM` (`twenty-shared` enum: SUNDAY 0, MONDAY 1, SATURDAY 6, SYSTEM 7), with
  `timeZone: "system"` — which is why the reference row reads `System settings · Sunday` under the
  capture locale.
- The port's `currentUser` answers `calendarStartDay: "MONDAY"` and `openRecordIn: "WORKSPACE"` as
  literals in `crates/server/src/metadata/api/handlers.rs:1933-1934`; neither column is in the
  SELECT list and `calendarStartDay` has no column at all
  (`crates/server/migrations/core/20260101000200_core_user_preferences.sql`).
- The sessions op is `query CurrentUserSessions { currentUserSessions { … } }` on `/metadata`
  (`Endpoint::Metadata`, not `/graphql`); it returns 185 rows whose keys are exactly
  `id isImpersonating isCurrent userAgent ipAddress country region city lastActiveAt`. The same
  selection against the port fails `Cannot query field "currentUserSessions" on type "Query"` /
  `GRAPHQL_VALIDATION_FAILED`; `grep -rn currentUserSessions crates/server/src` is empty.

Calendar start day — client closed, live value blocked by the server. `calendar_wire_day`
(`settings.rs:1006`) now reads both forms the reference can emit (Int `0`/`1`/`6` and the enum
strings `SUNDAY`/`MONDAY`/`SATURDAY`) and returns `None` for `7`, null or anything unknown, so the
SYSTEM case falls into the locale branch instead of being treated as a stored day. The row call site
(`settings.rs:1621`) passes `setting_value(user, "calendarStartDay")` (`:1424`), so a `currentUser`
that omits the key behaves like SYSTEM, and `calendar_start_day_text` (`:1108`) renders the reference
copy `System settings · <day>` where `<day>` comes from `detect_calendar_start_day()` (`:1382`,
`Intl.Locale.weekInfo.firstDay`) with the language-prefix table `locale_calendar_start_day` (`:1365`)
behind it — the same order upstream uses. Live proof, in the lane bundle: a CDP `Fetch` interceptor
that rewrites only the `/metadata` response body renders
`Calendar start day | System settings · Sunday` with `calendarStartDay: "SYSTEM"`
(`experience-calendar-system-branch.png`) and `Monday` untouched (`experience-calendar-wire-value.png`).
So the leaf's single missing/extra pair needs `handlers.rs:1934` to serve a real column (and to
deliver SYSTEM/null for that user) — no further client change. `openRecordIn` at `:1933` is the same
shape problem: upstream enum is `SIDE_PANEL`/`RECORD_PAGE`, the reference user's wire value is
`SIDE_PANEL`.

Profile Devices — ported to the field boundary. `CURRENT_USER_SESSIONS_QUERY` (`settings.rs:32`)
carries the reference selection verbatim and `load_current_user_sessions` (`:137`) returns an empty
`Vec` on any transport or GraphQL error, so today the page renders the section shell exactly as
before and lights up with no client edit once the server registers the op. Structure follows the
reference DOM in `reference-settings-profile.json`: the "Devices" heading and description always
render (`:740`), rows in `DeviceSessionsCard` (`:588`) / `DeviceSessionRow` (`:524`) carry the 16 px
`device-desktop` icon, the label span, the description span, and on the non-current rows the
`More options` menu button; the status pills are `Status`-shaped (turquoise `This device`, orange
`Impersonation`) and the logout button is gated by the same
`hasCurrentSession && some(!isCurrent)` rule (`:471`) that upstream uses. Labels come from the
`parseUserAgentDescription` matcher order (`:359`, `:369`), "last active" from the same ladder as
`crates/front-core/src/date_format.rs:80-119` plus Twenty's `< 30 s → now` guard (`:383`), and the
place string from `Intl.Locale` / `Intl.DisplayNames({ type: "region" })` with city → region fallback
(`:419`, `:497`). Because the rows cannot be captured on this branch, their geometry is locked by an
executable assertion instead of prose: `device_rows_carry_the_measured_reference_geometry`
(`:2607`) checks the CSS rules against the measured reference rects (label origin = section border +
12 px padding + 16 px icon + 8 px gap, 40 px row pitch, `data-divider` bottom border, 20 px pill with
the 4 px dot, 24 × 24 menu button). `cargo test -j 2 -p nudge-front-app` is 239 passed / 0 failed and
warning-free; four of the `device_session_relative` fixtures written in the previous lane were wrong
about the ladder (`2_699 → "45 minutes ago"`, `5_400 → "about 1 hour ago"`,
`19_800 → "about 5 hours ago"`) and the assertions now match the reference algorithm — the
implementation was not touched to make them pass.

Style deltas closed on the way, all measured on the profile leaf: `.settings-leaf .t-button`,
`.settings-leaf .t-input`, `.profile-picture-preview` and `.settings-card-shell` moved from
`border-radius: lg` to `md` (every reference button node computes 16 px —
`Button.module.scss:16` uses `border.radius.md` — ours computed 32 px); `.profile-picture-content`
gained `flex: 1 1 auto` so the helper line owns the 612 px reference box instead of collapsing to
313 px; `.settings-leaf .t-button-danger` now uses `--t-color-red11` (`Button.module.scss:139`, the
`danger` text token) rather than `--t-font-color-danger`; and the six inline buttons wrap their text
in `<span class="t-button-label">` (`crates/front-ui/src/components/button.rs:110`) so the icon/label
split matches the reference leaf model. Profile after this: container delta `{}`, 27 delta nodes of
which 20 are the `y`-only +48 px shell shift (open item 11); the other 7 are the `gap` items and the
`Deactivated` +8 px below. Cross-leaf regression unchanged: experience still 49 / 49 with 48 deltas,
developers 15, community 14, all `y`-dominated.

New open tasks (outside this lane's files):

1. Serve `calendarStartDay` (and `openRecordIn` as the upstream enum) from real columns —
   `crates/server/src/metadata/api/handlers.rs:1933-1934`, needs a migration next to
   `crates/server/migrations/core/20260101000200_core_user_preferences.sql`. Client is ready.
2. Register the `currentUserSessions` root query on `/metadata` with the nine fields above. Client
   is ready — `settings.rs:32`, `:137`.
3. Button/row gap ownership. Twenty puts `display: inline-flex; gap: var(--t-spacing-1)` on the
   `.t-button-content` span (`Button.tsx:81`, `Button.module.scss:226-227`) and leaves the button
   element at `gap: normal`; our leaf rules put the gap on the button itself
   (`settings-leaf.css:100-101`), which is why 4 profile buttons now differ by `gap` and +2 px width.
   Same class of problem on the card rows: the reference row wrapper carries `gap: 8px`
   (`Authenticator App` node, ours `normal`, +24 px width and `Deactivated` pushed 8 px right).
   Touching the shared `.t-button` block changes the already-measured developers/community leaves, so
   it needs its own pass with re-capture of all four routes.
4. Profile field labels: the reference `<label>` element itself owns the text (kind `label`), ours
   wraps `<span class="profile-field-label">` inside it (kind `text`) — 2 missing / 2 extra pairs,
   plus the fixture-driven name/email pairs (`Parity Probe` / `parity-probe-…@refhq.te` vs the local
   empty-name user at `probe@local.test`).

### Kanban-hardening replay verdicts (replay-kanban-hardening lane, 2026-12-01)

Branch `feature/kanban-hardening-gpt` (`9a01129` + `4deec9a`, tip `4deec9a`) forked before main's
field-lock refactor: its `row_write_access_filter_for_fields` no longer exists on main, which
splits the same concern into `row_write_access_filter` (`crates/server/src/query/runner/rls.rs:60`)
plus `row_locked_field_filter` (`:79`, compiled by `compile_field_lock_rules` `:414`) and the
pre-write gate `assert_locked_fields_were_unlocked` (`:1107`, wired at
`crates/server/src/query/runner/mutation.rs:430`). Per-delta verdicts:

- Pre-write denial with `PERMISSION_DENIED`, bulk rollback, before-image transition into a locked
  stage: covered by main. `update_denies_locked_rows_before_writing_and_keeps_valid_moves`
  (`mutation.rs:1036`) asserts `locked_move.code() == PERMISSION_DENIED`, `bulk_move` denial with
  `stored_movable_after_denials` unchanged, and `closing` "the before image decides field
  authorization" — the same three facts the branch re-asserted under new fixture names.
- Unfiltered bulk (`filter: None`) rollback shape: ported as commit `4832599` — a fixture added to
  the test above, no product change, green against main's gate (`query::runner::mutation` 28/28
  with the `query::runner::rls` suite on the 5433/6380 harness). Non-vacuous: without the pre-write
  gate the unfiltered update would write the movable rows and the `expect_err` would fail.
- `row_uneditable_field_access_filter` / `reject_uneditable_field_rows`: dropped as a duplicate —
  main's `row_locked_field_filter` + `assert_locked_fields_were_unlocked` implement the same
  pre-write SQL gate (`LIMIT 1` probe over the locked candidate ids inside the owned transaction).
- Overlapping-rules direction (branch denied when ANY matched rule restricts a written field):
  dropped, wrong against the reference. Twenty 2.61 intersects the uneditable lists of all
  matching update-granting rules
  (`packages/twenty-server/src/engine/permissions/internal/field-access/utils/find-inaccessible-field-metadata-ids-on-record.util.ts:40-41`,
  `every(...)`), and rules listing nothing participate so one matching listing-empty rule makes a
  field visible (`find-rls-rule-inaccessible-fields.util.ts:13`). Main's per-field
  NOT(OR of non-restricting rules) (`rls.rs:422-441`) is exactly that intersection, and its
  `overlapped` assertion keeps the reference behaviour; the branch would have denied a write the
  reference allows.
- Branch rls unit tests (empty written set → no filter, unrelated field → no filter, locked-rule
  predicate shape): covered by main — `field_lock_is_absent_when_no_written_field_is_rule_restricted`
  (`rls.rs:2767`), `field_lock_denies_rows_matching_the_rule_that_locks_the_written_field`
  (`:2751`), `field_lock_denies_every_row_when_all_rules_lock_the_written_field` (`:2782`).
- `rust/tools/verify-kanban-browser.mjs`: dropped, does not port cleanly. Its card assertion
  expects `aria-keyshortcuts="Space ArrowLeft ArrowRight Enter Escape"` while main renders
  `"Space Enter Escape ArrowLeft ArrowRight ArrowUp ArrowDown x shift+x ctrl+a meta+a"`
  (`crates/front-app/src/record_views.rs:1201`), and the Space-pickup/Escape-cancel path depends on
  the branch's front-app diff (`record_index.rs`, `records.rs`, `record_views.rs`), out of this
  lane's scope. The companion `pressKey` helper (`ui-parity-cdp.mjs`) was dropped with it.

Residual gaps owned by other lanes (branch surfaces left untouched here): the principal/apiKey ACL
widen (`events/acl.rs:48-135`, `events/gate.rs:513-533`), the view-mutation ops
`replaceViewFilters` / `replaceViewSorts` (`metadata/api/handlers.rs:150,161` plus
`metadata/api/views.rs` +700 and `service.rs` +525), and the branch's front-app kanban changes.
### Name-column width verification (feature/name-column-294 lane, 2026-12-01)

The batch premise — desktop Name 210 px versus a reference ~294 px — does not reproduce.
Live reference capture (`rust/tools/measure-objects-plane-geometry.mjs`, origin
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, 1440x700 window, headless inner viewport
1440x500, `rust/parity/ui/name-column-294-ref-desktop-2026-12-01.json`): drag 12 px @221,
checkbox 28 px @233, **Name 210 px @261** (`header-cell record-table-column-field-0`),
seven fields 150 px @471/621/771/921/1071/1221/1371, add-column 32 px @1521, head y=88 h=33,
head row 1340 px. No 294 track exists in the reference DOM, in the preserved 756x356
objects-plane captures, or in the `feature/objects-plane-dom` CSS experiment (its tip
`f8fd504` is an artifacts-only refresh; the geometry ideas were evaluated by the
desktop-pixel lane above). Upstream derives each field column from
`visibleRecordFields[i].size` px (`RecordTableStyleWrapper.tsx`,
`getRecordTableColumnWidthRules.ts`) and the row floor from
`computeLastRecordTableColumnWidth.ts` `widthOfBorders = recordFields.length + 1`; the
measured reference fill over the 1332 px track sum is +8 px (one border pixel per field
column).

Port state before this lane (second read-only server on `:3102`, `NODE_PORT` +
`NUDGE_FRONTEND_DIST` pointed at this worktree's `dist`, `nudge_objects_plane_dom` DB copy,
`/tmp/geometry-n294-port-before.json`): every field track already matched (Name 210 px),
but head row was 1332 px (no fill) and the grid origin was x=220 against the reference 221.

Ported in this lane:

- `--record-min-width` becomes `total + 72 + widths.len()`
  (`crates/front-app/src/record_index.rs:1908`) — the one-border-pixel-per-column term of
  the upstream `widthOfBorders` derivation; head row now measures 1340 px like the reference.
- `.record-table { margin-inline-start: 1px }` at ≥769px
  (`crates/front-app/assets/record-table.css:155`) reproduces the reference content origin
  x=221 (the reference shell spends one pixel on the drawer border before the grid; the
  settings-leaves open list item 11 records the same 220-vs-221 asymmetry). Grid-only
  inset: the app-bar/toolbar bands still start at 220 (`layout.rs`, not owned here).

Measured after (`rust/parity/ui/name-column-294-port-final-2026-12-01.json`): head row
x=221 w=1340, Name 210 @261, all field tracks and the add-column button at reference x.

Pixel comparison on this pair (1440x500 captures, tolerance 8 — not comparable to the
desktop-pixel lane's 1440x700 4.42 % figure): 48 205/720 000 = 6.70 % before →
42 657/720 000 = 5.92 % after (`/tmp/n294-pixel-before.json`, `/tmp/n294-pixel-final.json`).
The min-width change alone is pixel-neutral (the 8 px fill sits beyond the viewport); the
1 px inset moves the column bands. Per-column mismatch (`/tmp/n294-regions-after.json` →
`rust/parity/ui/name-column-294-regions-final-2026-12-01.json`): Name 9.73 → 5.38 %,
Emails 9.95 → 7.61 %, Created by 6.67 → 3.07 %, Company 6.41 → 3.07 %, Phones 8.05 →
4.42 %, Creation date 10.88 → 5.56 %, Job title 5.78 → 3.07 %, right edge 20.55 → 17.29 %,
drag+checkbox 10.23 → 10.47 %, left chrome 27.14 % unchanged; grid head band 15.93 →
7.77 %, row 1 band 15.97 → 13.28 %.

Text comparison: all grid tokens match; residuals are the shell-chrome list already recorded
by the desktop-pixel lane (`M`/`My Workspace`/`Opened` versus the port drawer labels).

Open items this lane does not close:

- Name-chip avatar hue: the port renders a red/pink initial circle, the reference a pale
  cyan one. The seed is `record["id"]` (`crates/front-core/src/record_fields.rs:437`) and
  the hue table lives in `crates/front-ui/src/components/avatar.rs` — both outside this
  lane's ownership.
- The head bottom border renders one pixel lower than the reference (port line at y=120,
  reference at y=119); the rule is the shared border in `crates/front-app/assets/style.css:332`,
  not owned here.
- The shell 1 px origin for the app-bar/toolbar bands and the drawer label cluster
  (`col-left-chrome` 27.14 %) — `crates/front-app/src/layout.rs`.
- The `:3000` server redirects sign-in to the reference origin (`ws-…localhost:3001`), so
  port captures must use a second server with `NUDGE_FRONTEND_DIST` and the private
  `nudge_objects_plane_dom` DB copy, as in the objects-plane lane recipe.

### Record-chip hue and head bottom border (feature/record-chip-hue lane, 2026-12-01)

Closed the two style/seed residuals of the name-column lane above; code landed as `b5be689`,
merged into main as `b9aa31e` (worktree removed mid-session; this section is the follow-up
documentation).

Chip hue — the port rule is upstream-faithful; the observed red-vs-cyan difference is fixture
data, not code.

- Upstream seed chain: `RecordChip.tsx:83,105` (twenty-2610
  `modules/object-record/components/RecordChip.tsx`) passes `colorSeed={record.id}` into
  `AvatarOrIcon`; `AvatarRoot.tsx:34-46` resolves background `variant 4` (soft; 5 outline),
  text `variant 12`, border `variant 6` through `stringToThemeColorP3String.ts:9-17`
  (`hash = charCode + ((hash << 5) - hash)`, `abs(hash) % 25`) over the 25-hue
  `MainColorNames.ts` table.
- Port counterparts: seed `record["id"]` (`crates/front-core/src/record_fields.rs:437`), same
  hash (`js_hash`, `HUES`) in `crates/front-ui/src/components/avatar.rs`; the chip test at
  `record_fields.rs:1327` already pins the seed to the reference id.
- Live reference probe (`rust/tools/capture-chip-hue.mjs`, origin
  `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, `/tmp/chip-hue-ref.json`): row id
  `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, avatar background `color(display-p3 .821 .941 .959)`
  = `--t-color-cyan4`, glyph `display-p3 .108 .232 .277` = cyan12; the rule applied to that id
  yields `cyan` — the reference renders exactly what this port computes.
- Port harness rows carry their own uuid (`3334c409-eb3a-4d49-b367-dc926b621f1f` in
  `nudge_ui_parity`/`nudge_objects_plane_dom` `workspace_a3bf393s7kp6gbv2vvhv3ypbj.person`),
  which hashes to `red` — hence the pale red circle against the reference cyan.
- Proof of equivalence: private copy `nudge_chip_hue_20261201` (from `nudge_objects_plane_dom`)
  with the Bob Diaz id set to the reference uuid, served on `:3103` (shared-target
  `nudge-server` + this worktree's trunk `dist` via `NUDGE_FRONTEND_DIST`): the port chip
  renders background `display-p3 0.821 0.941 0.959` and row pixels (202,241,246)/(44,90,101) —
  identical to the reference row pixels (`/tmp/chip-hue-port-after.json`,
  `/tmp/chip-hue-port-after.png` vs `/tmp/chip-hue-ref.png`).
- Added `the_reference_bob_diaz_id_seeds_the_pale_cyan_chip` in
  `crates/front-ui/src/components/avatar.rs` (pins cyan4/cyan12 for the reference id and red
  for the port fixture id).

Head bottom border — port now mirrors the upstream cell-painted divider:

- Upstream: the head container is 33 px tall with no own border
  (`RecordTableHeader.tsx:16-21`, `RecordTableRowHeight.ts` `RECORD_TABLE_ROW_HEIGHT = 32`);
  each header cell is `height: 32` with `border-bottom: 1px border.color.light`
  (`RecordTableHeaderCellContainer.tsx:11-21`, condition
  `hasRecordGroups || !isFirstRowActiveOrFocused || isRecordTableScrolledVertically` at
  `RecordTableHeaderCell.tsx:82`); the drag column border is `background.primary` (white,
  invisible) — `RecordTableHeaderDragDropColumn.tsx:21-22`; checkbox column
  `RecordTableHeaderCheckboxColumn.tsx:23-25`. Measured reference line: y=119, #f1f1f1,
  container `borderBottomWidth: 0px`.
- Port before: the shared rule at `crates/front-app/assets/style.css:332` put
  `border-bottom: 1px solid var(--t-color-gray5)` on the 33 px head/row containers → line at
  y=120, #ebebeb, drawn under the drag column too.
- Ported (style.css:332 split): group rule keeps grid/height/columns;
  `.record-table-row, .record-table-add-new, .record-table-aggregates` take
  `border-bottom: 1px solid var(--t-border-color-light)` (reference row line measures #f1f1f1
  at y=153); `.record-table-head { align-items: start }` and
  `.record-table-head > [role=columnheader] { box-sizing: border-box; height: 32px;
  border-bottom: 1px solid var(--t-border-color-light) }`; `.cell-drag` (no role) stays
  borderless as upstream.
- Measured after (`/tmp/chip-hue-port-after.png`, inner viewport 1440x500): head line at
  y=119 #f1f1f1 for x=240/300/700, white at x=224 (drag column), row1 line y=153 #f1f1f1 —
  all matching the reference samples from `/tmp/geometry-ref-desktop-after.png`.

Shell origin (item 3 of the brief): the split style.css rule does not drive the x=220-vs-221
asymmetry — that comes from the grid-only inset `record-table.css:155` plus the app-bar/toolbar
bands starting at 220 in `crates/front-app/src/layout.rs`; nothing changed, recorded here.

Open tasks this lane leaves:

- Harness fixture ids still diverge from the reference rows, so chip hues match only for
  id-aligned fixtures; aligning the seeded person/company uuids is a fixture task
  (`crates/front-core/src/record_fields.rs:437` is the seed site, no code change needed).
- The `shouldDisplayBorderBottom` condition (first-row active/focused, no groups, not
  scrolled) is not reproduced — the port paints the head cell border unconditionally; needs a
  row-focus state surface (record_index.rs, not owned here).
- Mobile head band with the new cell borders was not re-captured (<769 px hides the checkbox
  column, `record-table.css:234`); re-measure against the reference mobile capture before
  quoting mobile numbers.

### File-attachment replay status (2026-12-01)

Landed on main via `3ee21c1`: every core.file lifecycle write now bumps `"updatedAt" = now()`
(claim/detach/destroy tombstones in query/runner/files_field_sync.rs, upload completion and both
cancellation claims in file/upload.rs), matching upstream TypeORM `@UpdateDateColumn`; asserted in
the files-field, completion and tombstone-survival DB tests (12+12 green on the harness DB).
Still to replay from `feature/file-attachment-hardening-gpt` (`a7b2ccb`) - the session that owned
this analysis died before finishing: the record-destroy deletion queueing (`FilesFieldDeletionListener`
equivalent), the AppTarball OAuth-only upload guard, and the pendingUploadExpiresAt concept in
file/upload.rs. Main already supersedes: principal-kind in permissions/context, abortFileUpload and
the files-field URL enrichment. A retry lane must continue from the branch diff with this split.

#### Replay-2 verdicts (2026-12-01, lane `feature/replay-file-attachment-2`)

- Record-destroy deletion queueing — SUPERSEDED, with a regression test added (`f97c45b`).
  Upstream `FilesFieldDeletionListener` (twenty-2610
  `.../file/files-field/listeners/files-field-deletion.listener.ts:36`) fires on the DESTROYED
  batch event, collects every FILES-field `fileId` unconditionally, and queues
  `FilesFieldDeletionJob` → `deleteByFileId` → `deleteFile`, which removes the storage object and
  hard-deletes the `core.file` row (`.../file-storage/services/file-storage.service.ts:949`).
  Main reaches the same terminal state on the same trigger: `release_file_fields_on_destroy` runs
  only for `FilteredMutationKind::Destroy` (query/runner/mutation.rs:325,452-456), sets the row
  tombstone (query/runner/files_field_sync.rs:231), and `cleanup_stale_files_at` reaps the tombstone
  by `deletedAt IS NOT NULL AND path LIKE 'files-field/%'` — object then row (file/upload.rs:1616,1679-1717).
  The branch's `record_files_for_deletion`/`soft_delete_record_files` duplicate that chain behind a
  GraphQL event hop and add `status='UPLOADED'`+`isTemporaryFile:false` filters that upstream does
  not apply (they would skip PENDING and temporary files upstream still queues), so they are not
  ported. New test `a_hard_deleted_record_has_its_files_field_objects_removed_by_cleanup` drives the
  real hard-delete path and asserts both the row and the on-disk object are gone after the reaper.
  Residual: the physical removal is done by the periodic `cleanup_loop` (file/upload.rs:1815), not a
  deleteCascadeQueue worker; a synchronous queue consumer would be the only delta and lives outside
  the owned files.

- AppTarball OAuth-only upload guard — SUPERSEDED at the wrong layer, no port.
  Upstream enforces it in the resolver guard `CreateFileUploadPermissionGuard`
  (twenty-2610 `.../file/file-upload/guards/create-file-upload-permission.guard.ts:30`): deny when
  `fileFolder === AppTarball` AND `getScopedCallingApplication(request.application)` is defined, i.e.
  deny only non-OAuth-only *calling applications*; users and OAuth-only apps pass
  (`.../application/utils/get-scoped-calling-application.util.ts`). It is a permission/entry concern,
  not a file-upload-service concern — `file-upload.service.ts` only lists AppTarball in the folder
  sets. The branch put the guard in query/entry/graphql.rs:2223 keyed on
  `application_source_type.is_none_or(|s| !s.eq_ignore_ascii_case("OAUTH_ONLY"))`, which also denies
  a user caller (source type `None`), diverging from upstream. That entry file is outside this lane's
  ownership and main already carries principal-kind in permissions/context, and main's
  `create_file_upload` (file/upload.rs:326) takes no caller-identity parameter, so there is no
  faithful upload.rs enforcement point. Left for an entry/permissions lane.

- pendingUploadExpiresAt — SUPERSEDED; the concept is not upstream.
  twenty-2610 `.../file/file-upload/services/pending-file-cleanup.service.ts:39` has only
  `expiresAt`: PENDING files age out by `createdAt < PENDING_FILE_MAX_AGE_MS` and temp UPLOADED files
  by `settings->>'expiresAt' <= now`; no `pendingUploadExpiresAt` column exists anywhere in the file
  module. Main's `cleanup_stale_files_at` implements both upstream rules (file/upload.rs:1604-1615)
  plus a promoted files-field sweep that deletes the leaked staging prefix object by `createdAt`
  (file/upload.rs:1759-1810) — the same goal the branch served with `reap_expired_files_field_pending_prefixes`.
  Porting the invented timestamp would move main off the upstream `createdAt`/`expiresAt` semantics,
  so it is not ported.
### File-attachment replay (`feature/replay-file-attachment`, 2026-12-01)

`feature/file-attachment-hardening-gpt` (`6f7a7fa`, `a7b2ccb`) was replayed behaviour by behaviour
against main `a757db7` rather than merged: a direct merge conflicts across 10+ files because the
query entry, permissions engine and upload paths all moved after the branch was cut.

Ported:

- `updatedAt` refresh on every `core.file` lifecycle write — `3ee21c1`. TypeORM's
  `@UpdateDateColumn` bumps the column on each of these statements upstream, so the age of a row is
  the age of its last transition. Claim on attach
  `rust/crates/server/src/query/runner/files_field_sync.rs:398`, detach and destroy tombstone
  `:429` and `:237`, stale-temporary and cancellation claims
  `rust/crates/server/src/file/upload.rs:45` and `:69`, completion `:1261`. Test
  `every_files_field_write_of_a_carried_file_bumps_updated_at`
  (`files_field_sync.rs:1139`) plus the strengthened completion and cancellation assertions in
  `file/upload.rs`.
- The upstream `FileObject` output type for FILES fields — `d3598ce`. Main already projected the
  shape (`file_object_selection` `query/entry/graphql.rs:2442`, typename at `:2558`) but named the
  field type `RawJson`, which is what the reference client never sees. Scalar mapping
  `query/entry/schema.rs:759`, object spec `query/entry/graphql.rs:3748`, record emission arm
  `:4212`, tests `schema.rs:892` and `graphql.rs:5638`.
- The upload mutation contract — `a1bba47`. SDL `query/entry/schema.rs:229-231` and `:405`,
  introspection `query/entry/graphql.rs:4093-4102`, tests `schema.rs:905` and `graphql.rs:5680`.
  Shapes follow the upstream DTOs: `FileUploadTarget(fileId, uploadUrl, contentType, expiresAt)` and
  `FileWithSignedUrl(id, path, size, createdAt, url)`.
- The application-tarball denial for scoped calling applications — `2b7d141`, ported from
  `a7b2ccb`. Upstream refuses `createFileUpload` for `app-tarball` whenever the calling application
  exists and is not `oauth-only`
  (`twenty-2610/packages/twenty-server/src/engine/core-modules/file/file-upload/guards/create-file-upload-permission.guard.ts:30`),
  before the workspace-activation short circuit. Nudge accepted any principal holding `UPLOAD_FILE`:
  `FileFolder::AppTarball` sits in `DIRECT_UPLOAD` (`file/folder.rs:72`) with no principal rule.
  Predicate `query/entry/graphql.rs:3326`, call site `:3353`, test
  `the_app_tarball_upload_denies_a_scoped_calling_application` `:5009`. The test seeds an
  `UPLOAD_FILE` grant and shows the same scoped application still uploads a workspace picture, so a
  red run means the tarball rule fired and not the flag lookup.

Superseded on main, so not ported:

- The branch's deletion queueing (`record_files_for_deletion`,
  `record_files_for_deletion_in_transaction`, `soft_delete_record_files`,
  `soft_delete_record_files_in_transaction`, `files_for_record`). Main releases the files a record
  carries inside the destroy transaction itself — `query/runner/mutation.rs:456` calls
  `release_file_fields_on_destroy` (`files_field_sync.rs:208`), and updates go through
  `sync_file_fields_on_update` (`:99`). The branch's separate queue would double-write the same
  tombstones.
- The branch's `pendingUploadExpiresAt` marker for replayed presigned PUTs. Main reaps promoted rows
  by age instead (`file/upload.rs:1759-1783`), covered by
  `cleanup_removes_a_staged_copy_left_by_a_replayed_upload` (`:2151`).
- The branch's `is_files_field_value_selection` / `FileFieldValue` projection — main's
  `file_object_selection` carries the same job with the upstream typename.
- The branch's flat `application_id` / `application_source_type` fields on the auth context and its
  permissions delta — main models the same thing as `ApplicationIdentity` on the auth context and
  `ApplicationPrincipalRole::OAuthOnlyWithoutRole` (`permissions/context.rs:252-278`).
- The branch compared the literal `"OAUTH_ONLY"`, which no writer in this schema produces; a port as
  written would deny the tarball rule for oauth-only applications and allow it for the rest. The
  canonical literal is lowercase (`permissions/context.rs:320`) and the port matches it exactly.

Left open:

1. `fileFolder` is declared `String` in both the SDL and introspection, where upstream declares the
   `FileFolder` enum. The stored wire values are kebab-case (`file/folder.rs:79-98`) and the client
   sends `$fileFolder: String!` with `"files-field"`
   (`rust/crates/front-core/src/file_upload.rs:13`, `:251`); kebab names are not legal GraphQL enum
   values. An enum needs `FileFolder::parse` plus the front-core request change, which is outside
   this lane's file ownership.
2. Replay window for staged bytes: a files-field row that is hard deleted before a late presigned
   PUT lands leaves the staged object with no row to reap it (`file/upload.rs:1759-1783` keys on the
   row). Closing it needs an expiry token on the storage path, which is what the branch's
   `pendingUploadExpiresAt` attempted.
3. `cleanup_removes_a_staged_copy_left_by_a_replayed_upload` asserts a global counter
   (`file/upload.rs:2189`), so it reads rows other tests leave behind when the database is reused;
   `tools/test-workspace.sh:40` provisions a fresh database per run, which is why the assertion holds
   there and not in a repeated local run.
4. The branch's `tools/test-workspace.sh` environment overrides were not replayed — that file is
   outside this lane's ownership.
5. Suites run for this lane on a fresh database with `--test-threads=1`: `file::` 28 tests,
   `query::entry` 58, `query::runner::files_field_sync` 12, `cargo clippy -p nudge-server --bins
   --tests` without output. The whole-workspace gate was not run here.
## Live command-menu measurement (2026-12-01)

Evidence: `parity/ui/command-menu-reference-{default,typed,filter}.json/.png` (Twenty 2.61.0,
:3001, viewport 1440x700) and `parity/ui/command-menu-nudge-{before,after}.{json,png}` (this
branch's Trunk dist served on :3118 via NUDGE_FRONTEND_DIST; the parity workspace was seeded
with Acme Corp and Initech through the port's own GraphQL). The reference splits two surfaces —
⌘K opens the CommandMenuDisplay page and the search button / `/` opens the Search page — while
the port keeps one merged list, so the captured Search-page geometry is the parity target.

Node diff (reference / port before / port after):

| facet | reference | port before | port after |
| --- | --- | --- | --- |
| panel | 400 px docked, position static, no shadow | 500 px fixed, strong box-shadow | 400 px, shadow cleared |
| header | 48 px, gap 16 px, bg p3 .988, border-bottom p3 .922, pad 0 8px | 48 px, gap 4 px | gap 16 px, colors from shared tokens |
| input | 13 px at x 1049, no leading icon, text height 16 px | 15.99 px at x 971 behind an 18 px search icon | 13 px at x 1049, height 18 px |
| right cluster | funnel + expand + close buttons | close only | filter (24 px) + close; expand still missing |
| section heading | "Results" 11.05 px / 600 / p3 .702, pad 8px 4px 4px, y 56 h 26 | "Commands" 11.96 px / 600 / .6, pad 8px 10px 4px | "Results" first, 11.05 px / .702, 8px 4px 4px, y 56 h 26 |
| row pitch | 32 px rows, 2 px gap (ys 82/116/150/184) | 32 px pitch, no gap | ys 82/116/150/184 |
| record avatars | letter chip 16 px fs 12, circle for person, 4 px square for company/note, colorSeed = recordId | object icon | Avatar colorSeed=recordId with the same shapes |
| search execution | runs on empty input (recents), 300 ms debounce | requires len >= 2, 200 ms | empty-query recents, 300 ms |
| Search wire | limit 30, filter {}, included list derived from searchable objects | included/filter null | limit 30, filter {}, derived included |
| backdrop / footer | none / none | none / none | unchanged |
| object filter | 200 px popup: "Object" header, search box, separator, 32 px rows, "Show hidden objects" | absent | 200 px popup: header, search box, separator, 17 icon rows at 32 px, hidden-objects switch |

Open items:

1. `rust/crates/front-core/src/query_builder.rs:298` builds the Search document from only the
   variables that are set and never selects `__typename`; the reference always declares all six.
   `query_builder.rs` is not owned by this lane.
2. The merged surface (`command_menu.rs:1023` prepends records) cannot reproduce the reference
   section taxonomy (Selection / View / This object / Ask & find / Create record / Workspace /
   Go to / Developer / Fallback) because `CommandMenuItem` in
   `rust/crates/front-core/src/metadata_store.rs` carries no `section` field.
3. `command_menu.rs:443` sorts the derived included list by plural label; the reference keeps
   readable-object order and its workspace exposes more searchable objects (workspaceMember,
   messageCampaign, messageList) than the port parity metadata — fixture split, not client logic.
4. Motion and placement: `rust/crates/front-app/assets/style.css:602` still slides a fixed
   overlay with `translateX` while the reference animates the docked wrapper width, and
   `style.css:629` keeps 100 vw on mobile. `style.css` is not owned by this lane.
5. The header right cluster (`command_menu.rs:1120-1131`) lacks the reference expand button.
   The filter popup (`command_menu.rs:1135`) now carries the reference row shape (32 px rows,
   12 px radius, object icons, selection checks, hidden toggle, auto-focused search box), but
   the toggle is a custom switch rather than the reference control and the object set differs
   as noted in item 3 (`parity/ui/command-menu-nudge-after-filter.json`).
6. Selecting a task or note navigates (`command_menu.rs:1063-1069`); the reference opens those
   two object types in the side panel instead.
7. Input box is 18 px tall against the reference 16 px text height (browser default padding in
   `rust/crates/front-app/assets/command-menu.css:3`).
8. Port metadata stores `company.name` as TEXT where the reference uses FULL_NAME, so the seed
   mutation needed a plain string — a metadata-plane difference outside this lane.
9. The reference truncates the hidden-objects label to "Show hidden obje…" where the port hard-
   clipped it: both live surfaces measure the same 128 px text run against the same 126 px label
   box (scrollWidth 128 / clientWidth 126 probed on both origins, byte-identical Inter latin-400
   woff2 and identical computed text styles), and the reference Text `.truncate` carries
   `text-overflow: ellipsis` (twenty-ui Text.module.scss) while
   `rust/crates/front-app/assets/command-menu.css:27` had only `overflow: hidden`. The ellipsis
   declaration is now on the port rule; the recapture
   (`parity/ui/command-menu-nudge-after-filter.{json,png}`) shows the reference ellipsis dots at
   x 1348/1352/1356 on both sides and the popup-region pixel diff measures 1.15% after 1.27%
   (165 equal node facets; the 4 Base UI carrier keys of item 10 remain).
10. The 4 remaining differing capture keys in `command-menu-*-filter.json` (240 equal) are Base UI
    two-element carrier differences: the reference splits a positioner div (position static,
    zIndex auto, transform) from the skin div (`data-dropdown-content`,
    `max-block-size: var(--available-height)` = 659.5 px collision-padded) while the port carries
    position/zIndex 2147480000 and `calc(100vh - 36px)` = 664 px on one element. Popup rect
    (1204, 36, 200, 289) and painted styles are equal on both sides.
### Record show page (show-page-parity lane, 2026-12-01)

Reference is the read-only Twenty 2.61.0 at
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/objects/people` (the minted token is bound to
that `.localhost` origin; `127.0.0.1:3001` answers but carries no session). Nudge side is a second
read-only `nudge-server` on `:3010` with `NUDGE_FRONTEND_DIST` pointed at this worktree's
`crates/front-app/dist`, sharing `/tmp/nudge-server.env` and the parity database. Only reads were
exercised — one probe sign-in per origin (`POST /auth/login-token` + `/auth/tokens`, which now
requires `workspaceId` in both bodies), a `GET` of the people list, and a row click. No row was
seeded, updated, or dropped on either database. The Nudge token is minted against the `:3010`
origin and expires in ~30 min, so it is re-minted before every capture.

Harnesses owned in this lane:

- `rust/tools/capture-show-page.mjs` — headless Chrome at 1440x900, seeds `nudge.token` /
  `nudge.workspaceId` / `nudge.serverUrl` (or logs the reference in through the UI flow), clicks the
  Bob Diaz row, waits on `.record-side-panel[data-side-panel]`, and emits the panel subtree
  (tag / class / rect / aria / text + ~20 computed styles incl. `borderTop*` / `boxShadow`) to
  depth 14, cap 900 nodes, skipping `display:none` and 0×0 textless nodes, plus a PNG.
- `rust/tools/probe-show-page-avatar.mjs` — synthetic pointer/mouse click on the row and an avatar
  dump (tag / class / aria / style / rect / fontWeight / fallback) on either origin.

- `rust/tools/show-page-diff.mjs` — re-keys the reference subtree onto the port chain (`aside` =
  `p`), then reports per-chain tag / text / rect / 15 computed-style deltas as `match`, `diff`,
  `ref-only` or `port-only`. Run against both captures it gives the counts below.

Artifacts: `rust/parity/ui/show-page-reference-2026-12-01.{json,png}` (51 nodes),
`show-page-nudge-before-2026-12-01.json` (57 nodes), and
`show-page-nudge-after-2026-12-01.{json,png}` (133 nodes), plus
`show-page-reference-pagelayouts-2026-12-01.json` (live proof that the reference probe workspace
answers `getPageLayouts == []`).

`show-page-reference-check-2026-12-01.{json,png}` is a second, independent reference capture taken
after the porting work (fresh UI sign-in, network log on). It reproduces the first capture node for
node — 51 nodes, header band `sg7cuz1`, and a zero-child scroll container `s1n20cjt` — so the empty
reference body is a property of the probe workspace, not a stale capture.

Chain-aligned counts (`show-page-diff.mjs`, reference 50 nodes): before `0` matched / `2` diff /
`48` reference-only / `55` port-only; after `12` matched / `17` diff / `21` reference-only /
`104` port-only. The `port-only` surplus is the field-row subtree, which the reference does not
render here; the surviving `diff` rows are the panel-root drag layer, `record-side-panel-content`
and `side-panel-show-body` (residuals 1 and 5 below).

Node-by-node header/footer bands (reference `linaria` hash → semantic class, measured):

| Region | Before (this lane start) | After | Reference |
| --- | --- | --- | --- |
| Header band | `record-side-panel-header` 399x48 fs 13, gap 8 | 399x48 fs 15.99, bg .988, gap 16, pad 0 8 | `sg7cuz1` 399x48 fs 15.99 bg .988 gap 16 pad 0 8 |
| Header content | `side-panel-navigation` prev/next chevrons (28x28) + `record-side-panel-eyebrow` "Person" (11.96) + plain "Bob Diaz" text | identifier bar chain (below) | identifier bar chain |
| Identifier | — | `side-panel-identifier` 311x24 fs 13 fw 600 gap 4 | `spkh7og.s9pz9l0` 311x24 fs 13 fw 600 gap 4 |
| Identity group | — | `side-panel-identity-group` 94x24 (direct child) | `s1eqqk87` 94x24 (direct child) |
| Avatar tile | — | `side-panel-avatar-slot` 24x24 rad 8 bg gray2 → 16x16 Avatar @(1053,16) | `s1dpib2r` 24x24 rad 8 bg gray2 → 16x16 @(1053,16) |
| Title | — | `side-panel-title-text-container` 66x24 gap 8 → h3 → label (pad 0 5 rad 16) → value "Bob Diaz" | `srwdme1` 66x24 gap 8 → `shap17u` h3 → `s1gcxrdc` → `_typography_trunc` |
| Actions | `side-panel-actions` 60x28 @(1372,10); external-link 28x28 "Open full record page" + x 28x28 "Close record details" | 56x24 @(1376,12) fs 15.99; maximize 24x24 fs 13 "Expand record" @(1380,12) + x 24x24 fs 13 "Close side panel" @(1408,12) | `svmes4p` 56x24 @(1376,12); 24x24 fs 13 @(1380,12) + @(1408,12) |
| Footer | prev/next lived in the header | `side-panel-footer` 399x41 @(1041,859) bt 1px .945 bg .988; `side-panel-footer-actions` 375x24 @(1053,868); Options 24x24 fs 13 @(1396,868) | `slo7uxn` 399x41 @(1041,859); `sj6fkcv` 375x24 @(1053,868); Options 24x24 @(1396,868) |
| Field rows | — | 9 rows (Name=Bob Diaz, Last update="3 days ago", rest blank) each heading (icon 16 + label 11.96) + value fs 13 | reference body empty in probe workspace (0 RECORD_PAGE layouts) |

Ported in this lane (`crates/front-app/src/side_panel.rs`, `crates/front-app/assets/show-page.css`):
the header was rebuilt from a navigation-strip + eyebrow layout into the reference identifier bar —
the `side-panel-identifier` → `side-panel-identity-group` → (`side-panel-avatar-slot` + 
`side-panel-title-text-container`) chain now nests node-for-node like `RecordIdentifierBar` /
`HeaderIdentifier`, with the measured typography (13 px / 600), the 24 px transparent-gray tile
holding a 16 px circle Avatar seeded from the record id, and the header band at 15.99 px / 16 px gap.
The double identity wrapper was collapsed to the reference's single `s1eqqk87` level. The actions row
and every icon button now read 13 px, and the prev/next affordance was moved into the footer Options
menu so the header matches the reference. `avatar_seed` (`side_panel.rs:372-377`) reads the record id,
which matches `RecordIdentifierBarTitle.tsx:93` `colorSeed: objectRecordId`. All rules stay prefixed
`.record-side-panel[data-side-panel]` because `style.css` is out of this lane's scope.

Open items (not closed in this lane):

1. Panel root wrapper — the reference nests `div.sobflnn` > `aside.s1kdkk32`; ours is a single
   `aside.record-side-panel.routed-record-side-panel` inside the shell (`side_panel.rs:893`). The
   `side-panel-resizer` is an 8 px strip (`side_panel.rs:911`) where the reference uses a full-panel
   399x900 absolute drag layer.
2. Avatar affordance — the reference renders the avatar as `<button aria-label="Bob Diaz">` because
   the record is editable; ours is `<span class="t-avatar-root">` with no aria, owned by the design
   system (`crates/front-ui/src/components/avatar.rs:205`, whose own tests assert `<span>`). Fixing
   the tag needs the click-to-edit path, which is not ported: `RecordDetails` rows
   (`side_panel.rs:306-318`) carry no click handler.
3. Avatar hue — the seed is the record id on both sides, but the fixtures use different UUIDs, so the
   tile background diverges (ref `p3 0.821/0.941/0.959` vs ours `0.999/0.866/0.866`). Separately,
   `js_hash` (`avatar.rs:116-129`) diverges from Twenty's `charCodeAt(i) + ((hash << 5) - hash)` for
   long strings (e.g. `jane.doe@example.com`), not for the Bob Diaz UUID.
4. Empty-value rendering — both sides render blank, not `-`: `display_field_value_at` returns
   `String::new()` on null (`crates/front-core/src/record_fields.rs:311-314`). The brief's `-` premise
   does not hold for 2.61.
5. Field order — `show_fields` (`record_fields.rs:253-289`) orders by the `{singular}RecordPageFields`
   view, else all supported inline fields alphabetically with label-first, not the reference's
   page-layout widget order. The reference probe workspace has 0 RECORD_PAGE layouts
   (`show-page-reference-pagelayouts-2026-12-01.json`), so body parity is source-derived, not
   pixel-diffable.
6. Options menu content — the footer Options menu (`side_panel.rs:449`) lists Previous/Next record
   (panel history); the reference command menu offers record actions (edit title, delete, related
   tabs). That command subsystem is not ported.
7. Non-routed `RecordSidePanel` (`side_panel.rs:489-580`) renders header + details only — no footer,
   no `side-panel-page-surface` / `side-panel-show-body` wrappers — so it does not match the routed
   panel the reference corresponds to.
### Show-page residuals port (feature/show-page-residuals lane, 2026-12-01)

Works the seven open items above. Reference is the read-only Twenty 2.61.0 at
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, route `/objects/people`, Bob Diaz row.
Nudge side is a second read-only `nudge-server` on `:3012` (`NODE_PORT` + `NUDGE_FRONTEND_DIST`
pointed at this worktree's `crates/front-app/dist`), workspace seeded by
`rust/tools/seed-show-page-port.mjs` (creds `/tmp/sp-res-port-creds.json`). The lane server uses its
own database `nudge_show_page_res` on `127.0.0.1:5433`, so the `5444` parity-DB rebuild (new workspace
`225e7928-607e-438c-b6c2-950a7b675206`) leaves these captures valid; that row's UUID was nevertheless
set to the reference fixture id `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed` to test item 3, which is what
`rust/tools/seed-parity-fixture.py` inserts on the shared parity DB.

Harness changes in this lane: `tools/capture-show-page.mjs` emulates
`prefers-color-scheme` through `Emulation.setEmulatedMedia` (`CAPTURE_MEDIA_SCHEME`) because the
headless browser reports dark, which made every `color`/`backgroundColor` pair of the earlier
reference capture (`/tmp/sp-res-ref-2.json`, dark) compare against a light port capture.
`tools/show-page-diff.mjs` takes `SHOW_PAGE_ALIGN=aside|root` and normalises whichever capture is
rooted at the `aside`, so a shell-rooted capture is comparable with an aside-rooted one.
`tools/probe-show-page-actions.mjs` imported `ui-parity-cdp.mjs` from a deleted worktree path, and its
second-row finder only matched `[role=gridcell]`; the port grid emits `role="cell"`
(`src/record_index.rs:569`, `src/record_index.rs:689`), so the finder now accepts either and the
nav/Escape paths became reachable.

Counts are chain-aligned pairs against `/tmp/sp-res-ref-light.json` (50 aside / 51 shell reference
nodes) with `matched / mismatched / ref-only / port-only`. Before is
`/tmp/sp-res-port-before.json` (134 nodes, aside-rooted), after is `/tmp/sp-res-port-fixture.json`
(122/123 nodes, shell-rooted, the reference fixture UUID):

| alignment | before | after |
| --- | --- | --- |
| aside | 12 / 17 / 21 / 105 | 14 / 15 / 21 / 93 |
| root | 12 / 17 / 22 / 105 | 14 / 16 / 21 / 93 |

The intermediate capture with the lane-minted UUID (`/tmp/sp-res-port-after-recovered.json`) scored
13 / 16 / 21 / 93 aside — the extra mismatch was the avatar tile, which item 3 explains.

Item verdicts:

1. Panel root wrapper — closed for structure, open for positioning. Both frames now mark the shell
   (`side_panel.rs:637`, `side_panel.rs:983`) with `data-side-panel=""`,
   `data-click-outside-id="side-panel"` and `data-shrink-from-full-width="false"`, the aside lost
   the attribute, and the aside's first child is the full-panel drag layer
   (`side_panel.rs:640`, `side_panel.rs:1001`, CSS `show-page.css:12-19`: absolute, `z-index: 1`,
   100%x100%, `pointer-events: none`). Measured pairs: shell `400x900` at `x1040 y0` on both sides,
   drag layer `399x900` at `x1041 y0` on both sides (`dx0 dy0 dw0 dh0`). Remaining delta on `p`:
   `position: ref static / port fixed`, `zIndex: ref auto / port 21` — the reference root is a
   static flex child of the page layout that animates `width 0.3s`; ours is an overlay. The port
   also keeps the 8 px `side-panel-resizer` (`z-index: 2`, last aside child) which the reference does
   not have; it is the drag affordance the routed panel exposes.
2. Avatar affordance — open, blocked outside this lane's files. The reference button comes from
   `RecordIdentifierBarTitle.tsx:89` (`onClick: isAvatarEditable ? () => inputFileRef.current?.click()`)
   through `HeaderIdentifier.tsx:78` → `getAvatarButtonRender.tsx:23`, and `isAvatarEditable` is
   `onUploadPicture` from `useRecordImageIdentifierUpload.ts:37`, which requires
   `imageIdentifierFieldMetadataId` to resolve to a FILES field (person: `avatarFile`,
   `/tmp/sp-res-ref-person-fields.json`). The port's `ObjectMetadata`
   (`crates/front-core/src/projection.rs:7-38`) has `label_identifier_field_metadata_id` but no
   image-identifier id, so the panel cannot pick the upload target; `crates/front-ui` also renders
   the avatar root as `<span>` (`crates/front-ui/src/components/avatar.rs:205`). Geometry and tile
   colour already match: tile `24x24` `color(display-p3 0 0 0 / 0.039)` both sides, avatar
   `16x16` at `x1053 y15.5` both sides.
3. Avatar hue — closed, was fixture identity. Both sides seed from the record id
   (`side_panel.rs:432` vs `RecordIdentifierBarTitle.tsx:93`). With the lane row carrying the
   reference UUID `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, the pair is byte-identical:
   tile/background `color(display-p3 0.821 0.941 0.959)` and glyph `color(display-p3 0.108 0.232 0.277)`
   at the same `16x16` box `x1053 y15.5` in `/tmp/sp-res-port-fixture.json` and
   `/tmp/sp-res-ref-light.json`. The glyph chain `p.0.1.0.0.0.0.0.0.0.0.0.0` scores `match` with zero
   rect and style delta, and the tile chain `p.0.1.0.0.0.0.0.0.0.0.0` keeps an empty `styles` field
   with only the `ref button / port span` tag difference from item 2. With the lane-minted UUID the
   same tile pair differs in both colours (`p3 0.842/0.937/0.977` over `p3 0.108/0.232/0.277`), which
   is the expected consequence of a different id, not a different mechanism. `side_panel.rs:1202`
   pins the seed to the record identifier.
4. Empty-value rendering — closed. `RecordDetails` (`side_panel.rs:365-373`) renders
   `<div class="side-panel-field-empty">{label}</div>` when the formatted value is blank, per
   `RecordInlineCellDisplayMode.tsx:95` (`label ?? t\`Empty\``) and `:58-63`
   (`font.color.light`, `height: 20px`). CSS `show-page.css:282-291`. Live: 5 of 7 rows are empty and
   each shows its label at `20px`, `color(display-p3 0.702 0.702 0.702)`.
5. Field order — closed. `is_widget_field` (`side_panel.rs:275`) implements
   `isFieldMetadataEligibleForFieldsWidget.ts:12-30` (deletedAt, TS_VECTOR, POSITION, non-label `id`,
   always the label identifier) plus the AVATAR type and the `avatar*` names; `widget_fields`
   (`side_panel.rs:295`) orders by the object's `FIELDS_WIDGET` view `viewFields.position` over
   visible+active rows and falls back to metadata declaration order, matching
   `buildDefaultFieldsWidgetGroups.ts:17-24`. Live DOM order: Company, Linkedin, Emails, Creation
   date, Job Title, Phones, Created by — not alphabetical. `side_panel.rs:1225` asserts both paths.
   The reference body itself renders no rows (`s1n20cjt` 399x811 with 0 children in
   `/tmp/sp-res-ref-light.json`), so this stays source-derived rather than pixel-diffable.
6. Options menu content — structure closed, content open. The popup
   (`side_panel.rs:506-518`) carries `role="menu"`, `tabindex="-1"`, `data-side="top"`,
   `data-align="end"`, `data-click-outside-id="side-panel"`, `data-dropdown-content=""` and nests a
   `div role="group"`, matching the reference popup outer HTML in `/tmp/sp-res-ref-popup.json`
   (`<div data-side="top" data-align="end" role="menu" tabindex="-1" … data-dropdown-content>` >
   `<div role="group">`). Geometry: port popup `200x70`, right edge 1428, bottom 860, i.e. 8 px above
   the 868 Options button; the reference popup is `200` wide and `850..860` at the same anchor, but
   its group is empty (`198x8`, 0 children) because the record command actions are not rendered for
   this record. The port shows Previous/Next record (panel history), so those two items stay the
   divergence — the command subsystem is not ported. The reference popup's Base UI bookkeeping
   (`data-open`, `data-instant`, `data-type`, `data-base-ui-focusable`, `aria-labelledby`) is not
   mimicked: those are library internals with no styling or behaviour here. Radius is still ours
   (`--t-border-radius-sm`) vs the reference `16px`, owned by the overlays lane.
7. Non-routed `RecordSidePanel` — closed for wrappers and Escape. It now emits the same shell
   attributes, the drag layer, `side-panel-page-surface[data-page-surface="side-panel"]`,
   `side-panel-show-body[data-record-show-page-body]`, the scroller and `PanelFooter`
   (`side_panel.rs:640-660`), and its Escape handler skips the panel while the popup is open
   (`side_panel.rs:587`, `side_panel.rs:603-609`) like the routed frame
   (`side_panel.rs:761-767`). `side_panel.rs:1317` asserts both frames.

Behaviour kept, from `tools/probe-show-page-actions.mjs` against `:3012`. First pass on the seeded
row (`/tmp/sp-res-port-actions.log`): header title `Bob Diaz`, `Expand record` href
`/object/person/2c848746-3f25-4d9d-a73f-a33ca9b15694` and the click lands on that route; Close
restores `/objects/people` and the shell unmounts; the popup opens with both record-nav items
disabled because that row is the only one the probe could see. Second pass after the `[role=cell]`
fix (`/tmp/sp-res-port-actions-2.log`), with the fixture row plus two more people: opening a row
sets the title, clicking `Ada Lovelace` re-titles the panel to `Ada Lovelace`, the popup then
reports `[["Previous record",false,true],["Next record",true,true]]` — Previous enabled, Next disabled
because the newly-opened row is the newest entry in the panel history, both with their icons — and
opens at `200x70` with `right: 1428`, `bottom: 860` against an Options button at `top: 868`
(8 px gap). Activating `Previous record`
returns the title to `Bob Diaz` and unmounts the popup; reopening it and pressing Escape reports
`menuClosedOnEscape: true`, and the panel is still there for the next step to use — clicking
`Expand record` right after routes to `/object/person/bc41a498-…`. So Escape dismisses the popup
first and only then the panel (`side_panel.rs:603-609`, `side_panel.rs:761-767`), and the fresh
fixture row also shows the deep link carrying the reference UUID. `side_panel.rs:1360` asserts the
popup structure.

Gates: `cargo fmt --all`, `cargo test -j 2 -p nudge-front-app --bins` 245 passed
(`/tmp/sp-res-gate2-test.log`), `cargo clippy -j 2 -p nudge-front-app --bins --all-targets` exit 0
with zero warning lines (`/tmp/sp-res-gate2-clippy.log`, first full compile
`/tmp/sp-res-clippy-recovered.log`).

Still open after this lane: the overlay-vs-static shell position and the extra resizer strip (1),
the avatar upload affordance (2, needs `imageIdentifierFieldMetadataId` in
`crates/front-core/src/projection.rs` and a `<button>` root option in `crates/front-ui`), the
record command-menu items inside the popup (6), the popup radius (6, overlays lane), and the icon
wrapper spans (`span._content` > `span._icon` > `span._icon_1qwl0` vs our inline `svg.tabler-icon`),
which keep ~6 header chains misaligned.

### Drawer column geometry port (feature/drawer-pixel lane, 2026-12-01)

Closes the "App-bar content … drawer nav list" open item of the desktop-grid section for the
drawer column. Reference is the read-only Twenty 2.61.0 at
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, route `/objects/people`, light theme.
Nudge side is a second read-only `nudge-server` on `:3120` with `NODE_PORT` +
`NUDGE_FRONTEND_DIST` pointed at this worktree's `crates/front-app/dist`, sharing
`/tmp/nudge-server.env` and the `nudge_ui_parity` database. Both captures force a 1440x700
viewport through `Emulation.setDeviceMetricsOverride` (the reference's own chrome otherwise
reports 1440x500). Only reads were exercised; no row was written on either database.

Harnesses added in this lane:

- `rust/tools/measure-drawer-geometry.mjs` — CDP probe of the drawer root (rect, computed
  styles, `justify-content`, border), every nav row (rect, padding, gap, radius, font, icon
  box, label box), the app-bar children and a PNG per side. The reference path signs in
  through the form; the port path seeds a minted workspace token.
- `rust/tools/mint-drawer-token.py` — `signIn` → `getAuthTokensFromLoginToken` against
  `/metadata`, writes `{origin, token, workspaceId}` (token never printed).
- `rust/tools/diff-drawer-geometry.py` — renders a capture as a y-sorted geometry table.
- `rust/tools/compare-drawer-regions.py` — band-level pixel diff (tolerance 8) over the
  drawer column, plus `drawerColumnRatio` / `outsideDrawerRatio` / `frameRatio`.

Captures: reference `/tmp/drawer-ref-rows.json` + `.png`; port before (main `a757db7`)
`/tmp/drawer-nudge-before.json` + `.png`; port after `/tmp/drawer-nudge-after2.json` + `.png`;
region diffs `/tmp/drawer-regions-before.json`, `/tmp/drawer-regions-after.json`; mobile
regression check `/tmp/drawer-nudge-mobile.json` + `.png`.

Measured geometry (reference versus the port, 1440x700, expanded Home tab):

| Element | Reference | Port before | Port after |
| --- | --- | --- | --- |
| drawer root | 0,0 220x700, pad `0 0 16px`, `flex-start` | 0,48 220x652, pad `12px 8px`, `space-between` | 0,0 220x700, pad `0 0 16px`, `flex-start` |
| column divider | 1px medium at x=220 | aside `border-right` at x=219 | `.workspace-main` `border-left` at x=220 |
| header band | 0..48, pad `0 8px`, bottom border medium | absent (app bar spans the column) | 0..48, pad `0 8px`, bottom border medium |
| switcher chip | x=8 y=9.5 h=28, pad 3, r=16, avatar 16 @12,15.5 | in `.app-header` (brand block x=12 w=300) | x=8 y=9.5 w=169.45 h=28, pad 3, r=16, avatar @12,15.5 |
| header actions | x=162 w=50, two 24x24, r=16, icon 14 | none | x=188 w=24, one 24x24, r=16, icon 14 |
| tab strip | x=0 y=48 w=220 h=40, active tab x=8 y=53.5 | y=60..100, tabs at y=65.5 | x=0 y=48 w=220 h=40, tabs at y=53.5, icon @14, label @34 |
| nav rows | x=8 w=204 h=28, pad 4, border 1px transparent, r=16, icon @13, label @37, 13px/500 | x=8 w=203 h=32, pad `0 10px`, r=4, icon 18 @18, 13px/400 | x=8 w=204 h=28, pad 4, r=16, icon @13, label @37, 13px/500 |
| section title | 28px, pad `4px 2px 4px 4px`, r=16, 11.05px/600 tertiary | pad `16px 10px 6px`, 13px/500, no box | 28px, pad `4px 2px 4px 4px`, r=16, 11.05px/600 |
| section pitch | 12px between sections, 2px inside | `space-between` voids (72px before row 1) | 12px / 2px |
| active row | bg 239 (`transparent.light`), label 0.2 | never rendered | bg 239, label 0.2 |

Ported in this lane:

- The drawer owns its column: at ≥769px the app header starts at grid column 2 and the aside
  spans both rows (`crates/front-app/assets/drawer-tabs.css:89`, `:94`), so the band
  structure matches the reference (header 0..48, strip 48..88, rows from 96).
- Header band with the workspace switcher moved out of `.app-header` into
  `.drawer-header`, plus a wired Search action on the existing command-menu signal
  (`crates/front-app/src/layout.rs:278`, `:284`); the switcher chevron follows the reference
  at 16px and the `header-divider` is gone (`layout.rs:258` now holds the wordmark only).
- The 1px column divider moved from the aside's right border to
  `.workspace-main { border-left }` (`drawer-tabs.css:94`, `:102`) so the drawer content is
  exactly 220px wide and the divider lands on x=220 like the reference.
- Nav restructured into `.drawer-section` blocks with 12px inter-section / 2px intra-section
  gaps and an 8px top inset (`layout.rs:298`-`:331`, `drawer-tabs.css:177`, `:189`).
- Row/title geometry retuned to the measured values: rows 28px, padding 4px, 1px transparent
  border, `--t-border-radius-md`, 8px icon-text gap, 16px icons
  (`drawer-tabs.css:196`, `:205`, `:227`, `layout.rs:49`), section titles 28px with the
  reference padding and 600 weight (`drawer-tabs.css:196`).
- Active row highlight bound to the current route (`layout.rs:155`, `:157`, `:311`) and styled
  with `--t-background-transparent-light` + primary text, which is also the `:hover` pair
  per `NavigationDrawerItem.tsx:55-60`, `:112-118` (`drawer-tabs.css:213`).
- All of the above is scoped to `@media (min-width: 769px)`, so the ≤768px rail rules
  (`style.css:624`-`:627`, `record-table.css:174`-`:182`) are untouched; the mobile capture
  still reports the drawer and app header at 0x0 with `--t-zoom` 1.07692
  (`/tmp/drawer-nudge-mobile.json`).

Pixel diff (`/tmp/drawer-ref-rows.png` versus the port, tolerance 8, 1440x700):

- drawer column: 15 099/154 000 = 9.80 % before → 11 942/154 000 = 7.75 % after.
- outside the drawer: 3.46 % → 2.70 %; whole frame: 4.4258 % → 3.4743 % (the 4.42 %
  desktop-pixel baseline reproduces on this pair, so the two are comparable).
- bands (before → after): tab strip 20.52 % → 0.00 %, content gap 0.45 % → 0.00 %,
  right edge 12.46 % → 0.00 %, header band 15.45 % → 12.12 %, rows rest 4.85 % → 3.30 %,
  section 1 4.04 % → 12.16 %, row 1 86.24 % → 85.15 %, section 2 3.67 % → 6.74 %.
- The three bands that reached 0.00 % are pure geometry (strip position, the 8px gap under it,
  the divider x). Every band that still mismatches is content: the reference fixture renders
  an `Opened` section (one row, "People") and an empty `Workspace` section, so its drawer
  paints nothing below y≈194, while the port lists Getting started + 7 objects + Automations
  + Create new. Section 1, row 1 and section 2 got worse because the port's first row now sits
  at the reference's first *title* y; the row-1 5 620 px are the reference's 204x28 active
  chip (239 against the port's 252) that the port draws at y=286 instead.

Residuals, with the file:line that owns them:

1. Recently-opened section not ported — the reference's first section is `Opened`
   (`NavigationDrawerRecentItems` upstream); the port has no such state, so row 1 cannot
   converge. Nothing in `crates/front-app/src/layout.rs` today tracks opened records.
2. Header action cluster is one button, the reference has two (`layout.rs:284`): the second
   is "Collapse sidebar", which needs a desktop collapsed rail that
   `crates/front-app/assets/style.css:624` only defines for ≤768px, and
   `layout.rs:70` `drawer_is_collapsed_signal` is media-query-driven with no desktop setter.
3. Wordmark: the port keeps an 84x24 logo in the app bar (`layout.rs:259`); the reference has
   no wordmark in either band. `.header-brand` also still carries `min-width: 300px`
   (`style.css:302`, owned elsewhere).
4. Switcher label width is content ("Nudge workspace" 169.45px versus "My Workspace" 154px),
   so the chevron sits at x=157.45 versus x=137.33 (`layout.rs:281`); the workspace name is a
   literal, not `currentUser` metadata.
5. Nav list content still differs (7 objects + Automations + Create new versus the reference's
   sections) and `drawer-create` keeps the accent colour (`style.css:320`) — the reference
   exposes no such row.
6. The port's drawer background computes to `color(display-p3 .988 .988 .988)` and samples 252
   while the reference samples 249 for the same token: a capture colour-space difference, 3
   levels, inside the tolerance-8 band, so it contributes 0 px to every ratio above.
7. Canonical drawer rules remain in `crates/front-app/assets/style.css:313`-`:320` (the file
   is owned elsewhere); this lane overrides them from
   `crates/front-app/assets/drawer-tabs.css:88` onward, which loads later in
   `index.html` and therefore wins at equal specificity.

### Drawer content port (feature/drawer-content lane, 2026-12-01)

Closes the two content residuals the geometry section above left open (header action count, and the
nav section model). Geometry is unchanged — this pass only adds content. Reference is the same
read-only Twenty 2.61.0 fixture at `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, route
`/objects/people`, light theme, 1440x700. Nudge is a second read-only `nudge-server` on `NODE_PORT
=3130` with `NUDGE_FRONTEND_DIST` pointed at this worktree's `crates/front-app/dist`, sharing
`/tmp/nudge-server.env` and the `nudge_ui_parity` database (workspace
`aa77ebe9-93b9-421f-9b26-90f16b9043af`). Only reads were exercised; no row written on either
database. Baseline "before" is main `b843521` — the `/tmp/drawer-regions-after.json` the geometry
lane recorded (drawer column 7.75 %, row 1 85.15 %).

Reference drawer content, read from the DOM (`/tmp/drawer-ref-rows.json` clickables + own-text):

- Header actions are TWO 24x24 buttons (r=16, icon 14): `Search` at x=162 (opens the command menu)
  and `Collapse sidebar` at x=188. Upstream `useNavigationDrawerTogglePresentation.ts` renders
  `IconLayoutSidebarLeftCollapse` / `IconLayoutSidebarRightCollapse` and toggles
  `isNavigationDrawerExpanded`; button is `NavigationDrawerCollapseButton.tsx:33`.
- Nav is an `Opened` section (title y=96, one active row `People` y=126, upstream
  `NavigationDrawerOpenedSection.tsx`) then a `Workspace` section (title y=166 carrying a 24x24
  `Edit navigation` button at x=186 — `WorkspaceSection.tsx:127`, `IconTool`, opens
  layout-customization mode). The `Workspace` rows are empty in this fixture and nothing paints below
  y≈194; the old port content (`Getting started`, 7 objects, `Automations`, `Create new`) has no
  counterpart in the reference drawer.

Ported (only `layout.rs` + `drawer-tabs.css` touched):

- Second header action `Collapse sidebar` (`crates/front-app/src/layout.rs:287`-`:298`), wired to the
  same signal the tab strip already reads, so a click toggles a desktop rail (`class:is-rail`,
  `layout.rs:255`, styled from `crates/front-app/assets/drawer-tabs.css:228` onward: grid→48px,
  labels hidden, tab/nav icons centred, aria-label + icon swap to `Expand sidebar` /
  `IconChevronRight`). `front-ui` has no `IconLayoutSidebarLeftCollapse` (57 icons,
  `crates/front-ui/src/icons/generated.rs`), so the collapse glyph is the nearest available
  `IconChevronsLeft` (`layout.rs:296`) — a substitution, not a new icon port.
- Nav restructured to the Opened/Workspace model (`layout.rs:309`-`:367`): `Opened` is derived from
  the metadata objects whose route is active (`opened_objects`, `layout.rs:174`), so the current
  object renders there (one row `People`, `is-active`); `Workspace` keeps the real `navigation_objects`
  list as the fallback the fixture lacks and carries the presentational `Edit navigation` button
  (`layout.rs:340`). `Getting started`, `Automations` and the bottom `Create new` were removed and the
  now-unused `IconDots`/`IconStar`/`IconPlus` imports dropped.
- Tab strip + Settings tab behaviour from the drawer-tabs lane are untouched (both bands stay 0.00 %).

Measured band deltas (reference `/tmp/drawer-ref-rows.png` versus port-after
`/tmp/drawer-nudge-content-after.png`, tolerance 8, `compare-drawer-regions.py`, recorded in
`/tmp/drawer-regions-content-after.json`):

| band | before | after | delta |
| --- | --- | --- | --- |
| drawer-all (column) | 7.75 % | 2.76 % | −4.99 |
| header band | 12.12 % | 14.98 % | +2.86 |
| tab strip | 0.00 % | 0.00 % | 0.00 |
| content gap | 0.00 % | 0.00 % | 0.00 |
| section 1 (Opened title) | 12.16 % | 0.00 % | −12.16 |
| row 1 (People active) | 85.15 % | 0.00 % | −85.15 |
| section 2 (Workspace title) | 6.74 % | 0.50 % | −6.24 |
| rows rest | 3.30 % | 2.38 % | −0.92 |
| right edge | 0.00 % | 0.00 % | 0.00 |

The `Opened` title, the active `People` row and the `Workspace` title now land on the reference's
y=96 / y=126 / y=166 (verified in the port DOM capture), which is why row 1 falls 85 % → 0 and the
drawer column halves. Whole frame 3.36 %, outside-drawer 3.46 % (unchanged — app bar and body were
not touched). Gate: `cargo test -j 2 -p nudge-front-app` 232/232, zero warnings, `cargo fmt --all`
clean.

Residuals, with the file:line that owns them:

1. Header band rose 12.12 → 14.98 % even though both buttons now sit at the reference x=162/188. The
   switcher pill shrinks 169.45 → 154 px (flex-shrink) to make room for the second action, moving the
   chevron to x=143.91 against the reference's 137.33, and the whole delta is dominated by the
   workspace-name literal `"Nudge workspace"` (`layout.rs:280`) versus the fixture's `My Workspace` —
   the data mismatch geometry residual 4 already records; converging it needs the name from
   `currentUser`, not a content change here.
2. `rows rest` 2.38 %: the port lists its real objects under `Workspace` (`layout.rs:344`) while the
   reference fixture's `Workspace` section is empty, so the port paints rows the reference lacks.
   This is the sanctioned "fall back to the port's object list where the reference has none"; it
   converges only against a workspace with an empty navigation, not this fixture.
3. The desktop rail visual (`drawer-tabs.css:228` onward) is wired and reversible but its collapsed
   pixels are not captured — the parity harness measures the expanded default; the drawer-tabs lane's
   open item 1 ("collapsed mode not reachable at desktop") stays open for a collapsed-state diff.
4. `Edit navigation` (`layout.rs:340`) is presentational only: upstream opens layout-customization
   mode (`WorkspaceSection.tsx:127`), a surface the port does not have, so it is a static action.
5. `Opened` tracks only the currently-open route object (`layout.rs:174`), not a persisted recent
   history; a fresh load reproduces the reference's single `People` row but multi-item recency across
   navigation is not ported.
### Backend selection/argument validation + currentUserSessions (server-validation lane, 2026-12-01)

Closes the two open items the backend-ops-shape lane left on the `/metadata` surface: the HTTP
status + selection/argument validation that the reference enforces through graphql-js, and the
session list the settings "Devices" leaf needs. Every verdict below is pinned against the live
reference at `http://127.0.0.1:3001/metadata` (read-only); wire evidence in
`parity/backend/validation-probe-2026-12-01.json` plus the status matrix recorded here.

**deviceSessions premise is wrong.** The mission asked to add `deviceSessions` to `currentUser`.
Live probe rejects it: `currentUser { deviceSessions }` → HTTP 200 `Cannot query field
"deviceSessions" on type "User".` (GRAPHQL_VALIDATION_FAILED). The real surface is the root query
`currentUserSessions` → `[UserSession!]!`, backed by `core."userSession"`. Implemented that
instead; the settings "Devices" row list (UI_PARITY `:1317`, the settings-leaves lane) can now be
wired client-side against this root.

**UserSession reference shape** (introspected live): `id UUID`, `workspaceId UUID`, `authProvider
String`, `isImpersonating Boolean`, `userAgent String`, `ipAddress String`, `country String`,
`region String`, `city String`, `createdAt DateTime`, `lastActiveAt DateTime`, `expiresAt DateTime`,
`isCurrent Boolean`. `tokenHash` is a DB column the reference does NOT expose — selection of it is
rejected.

**Live status matrix** (this session's probe of the reference):

| call | reference HTTP | reference code |
| --- | --- | --- |
| `getPageLayouts(pageLayoutType: NOT_A_TYPE)` literal | 200 | GRAPHQL_VALIDATION_FAILED |
| `getPageLayouts(pageLayoutType:$t)` var="NOT_A_TYPE" | 400 | BAD_USER_INPUT |
| `checkUserExists(email:$e)` var=12345 | 400 | BAD_USER_INPUT |
| `checkUserExists` missing required `email` | 200 | GRAPHQL_VALIDATION_FAILED |
| `objects { bogusZzz }` unknown subfield | 200 | GRAPHQL_VALIDATION_FAILED |
| `findManyApplications(bogusArg:1)` unknown arg | 200 | GRAPHQL_VALIDATION_FAILED |
| `objects` unauthenticated (valid shape) | 200 | UNAUTHENTICATED |
| `currentUserSessions` unauthenticated | 200 | UNAUTHENTICATED |

The rule the implementation encodes: variable-value coercion failures → HTTP 400 + BAD_USER_INPUT;
literal / field / unknown-arg validation → HTTP 200 + GRAPHQL_VALIDATION_FAILED; validation runs
before authentication and before the public-op dispatch.

**Per-op verdict** for the 10 metadata roots this lane owns (all now go through
`metadata::api::selection::validate`):

| root | args spec | unknown subfield | unknown/missing arg | variable coercion |
| --- | --- | --- | --- | --- |
| `objects` | `paging!`, `filter!` | reject S1 fields | reject + required | n/a (composite) |
| `getPageLayouts` | `objectMetadataId`, `pageLayoutType:PageLayoutType` | reject | reject + enum | BAD_USER_INPUT |
| `checkUserExists` | `email!`, `captchaToken` | reject | reject + required | BAD_USER_INPUT |
| `trackAnalytics` (mutation) | `type!:AnalyticsType`, `name`, `event`, `properties` | reject | reject + enum | BAD_USER_INPUT |
| `currentUserSessions` | none | reject (UserSession set) | reject any arg | n/a |
| `findManyApplications` | none | reject (Application set) | reject any arg | n/a |
| `myConnectedAccounts` | none | reject | reject any arg | n/a |
| `frontComponents` | none | reject | reject any arg | n/a |
| `findManyLogicFunctions` | none | reject | reject any arg | n/a |
| `navigationMenuItems` | none | reject (plain list, rejects `edges`) | reject any arg | n/a |
| `minimalMetadata` | none | reject | reject any arg | n/a |

`aggregatePeople` and `findOneWorkspaceMember` are NOT `/metadata` roots — live probe: both return
`Cannot query field "..." on type "Query".` They belong to the `/graphql` query engine
(`query/runner`), outside this lane's owned files; left open there.

**Code pointers.**
- Validation hook (before auth + public dispatch): `crates/server/src/metadata/api.rs:208`.
- Registry + validator: `crates/server/src/metadata/api/selection.rs` — `TYPE_REGISTRY` `:14`,
  `ROOT_FIELDS` `:47`, `ARG_SPECS` `:60`, variable detector `from_variable` `:142`,
  `is_validated_root` `:271`, `validate` `:275`, `response_status` `:289`.
- `currentUserSessions` resolver: `crates/server/src/metadata/api/collections.rs:149`
  (row type `UserSessionRow` `:134`); dispatch arm `:35`; routed in
  `crates/server/src/metadata/api/handlers.rs:242`; accepted as metadata root in
  `crates/server/src/metadata/api.rs:506`.

**Tests.** 13 selection unit tests (parse+select+validate, no DB) in the `selection::tests`
module; the `current_user_sessions` DB test at `collections.rs:701` seeds live/revoked/other-user
rows and asserts filtering, `lastActiveAt DESC` order, `isCurrent`, and the `UserSession` shape.
`cargo test -p nudge-server metadata::api` → 128 passed; `cargo clippy --bins --tests --
-D warnings` → clean.

**Residuals (open, not done here).**
1. `isCurrent` is approximated as "most-recently-active row" (`collections.rs:190`); the reference
   marks the session tied to the presenting token. Needs a token binding on `AuthContext` — auth is
   not owned in this lane.
2. Composite input args (`objects.paging/filter`, `trackAnalytics.properties`) are validated for
   presence, not deep type-checked field-by-field the way graphql-js checks object literals
   (`selection.rs:60` ARG_SPECS carry no nested input-object field sets).
3. Selection recursion covers S1 fields plus the child types explicitly mapped in `TYPE_REGISTRY`
   children tuples; a child type not registered is left permissive (`selection.rs:132`).
4. `aggregatePeople` / `findOneWorkspaceMember` validation lives on `/graphql`, unaddressed here.
5. The settings "Devices" leaf (`:1317`) still renders the section shell only — consuming
   `currentUserSessions` is a frontend change in another lane.

### Credential wording, leaf ordering and payload selection on the remaining metadata roots (2026-12-01, feature/backend-validation-rest)

Lane worktree off main `ae5b3cc` (branch tip at start: `6df8b45`). Owns
`crates/server/src/metadata/api*` and `rust/tools/` probe scripts only; the reference stays
read-only (`http://127.0.0.1:3001/metadata`, no token, so nothing dispatches or writes).

**The wording split the reference actually implements.** Twenty registers
`removeSuggestionInErrorsRule` (`error.message.replace(/ Did you mean[^?]*\?/g, '')`) and
`NoSchemaIntrospectionCustomRule` through the hook
`useDisableIntrospectionAndSuggestionsForUnauthenticatedUsers`, gated on
`!isDefined(context.req.workspace) && isProductionEnvironment`. Two consequences the port did not
have before this lane:

1. unauthenticated `/metadata` validation errors carry **no** `Did you mean …?` hints;
   authenticated ones do. Encoded as `without_suggestion` `selection.rs:2299` +
   `hide_suggestions` `selection.rs:2319`, wired at `metadata/api.rs:215-219` behind
   `has_bearer_token` (`api.rs:656`, same shape as `auth/csrf.rs:13`);
2. variable-coercion errors keep their hints on both sides because they bypass
   `ValidationContext.reportError` — pinned by `variable_coercion_errors_keep_their_suggestions`
   (`selection.rs:2869`) and by the strip being gated on `!outcome.coerce`.

Credential matrix measured live on the same three documents (`getViews(viewTypes:[KANBA])`,
`createView(input:{namx:"a"})`, `getViews(viewType:1)`):

| credential | reference | port |
| --- | --- | --- |
| none | validation errors, hints stripped | validation errors, hints stripped |
| `Bearer <garbage>` | `Token invalid.` — auth answers before validation | validation errors **with** hints |
| valid (from `reference4.json` capture) | validation errors with hints | n/a (any bearer takes this branch) |

The middle row is the residual in *Residuals* §5, not a wording bug.

**Leaf rule and rule order.** graphql-js 16.14.2 puts `ScalarLeafs` (specifiedRules index 134)
before `ValuesOfCorrectType` (148) and `ProvidedRequiredArguments` (149, reports on `leave`), so a
root that is both argument-less and over-selected reports the leaf error first. `validate()`
(`selection.rs:2583`) now emits both directions before `validate_arguments`:
`Field "X" of type "T" must have a selection of subfields. Did you mean "X { ... }"?` and
`Field "X" must not have a selection since type "T" has no subfields.` — pinned by
`boolean_roots_reject_a_selection_before_their_arguments` (`selection.rs:3312`) and the reworked
`a_root_without_a_selection_is_rejected_with_the_full_type_text`.

**Analytics input is discriminated, not permissive.** Twenty's
`create-analytics.input.js` requires `type === 'pageview' && name` or
`type === 'track' && event`, else `EventLogEmitterException('Invalid analytics input',
INVALID_TYPE)` → wire `200 BAD_USER_INPUT` + `subCode: INVALID_TYPE`. Implemented in
`handlers.rs:1816` (`track_analytics`); DB-backed cases at `collections.rs:675` (TRACK+event
accepted, TRACK+name rejected, PAGEVIEW+empty name rejected).

**Payload selection now validated on mutation roots.** `ROOT_FIELDS` (`selection.rs:841`) gained
the 18 mutation roots whose result type exists in `TYPE_REGISTRY`:

| root | result type probed | reference message | port verdict |
| --- | --- | --- | --- |
| `createOneObject` | `Object` | `Cannot query field "object"/"bogusZzz" on type "Object".` | same |
| `updateOneObject` | `Object` | same wrapper rejection | same |
| `deleteOneObject` | `Object` | `… on type "Object".` | same |
| `createOneField` / `updateOneField` | `Field` | arg errors then `… on type "Field".` | same order |
| `createManyViewFields` | `ViewField` (list unwrapped) | `… on type "ViewField".` | same |
| `createView` | `View`, child `viewGroups`→`ViewGroup` | arg errors then `… on type "View"/"ViewGroup".` | same |
| `updateViewSort` | `ViewSort` | `… on type "ViewSort".` after required-arg error | same |
| `createOneIndex` | `Index` | `… on type "Index".` after 3 input errors | pinned by unit test |
| `createViewField`/`deleteViewField`/`updateViewField` | `ViewField` | table entry, live case not run | code path shared |
| `createViewFilter`/`updateViewFilter`/`updateView`/`deleteOneField`/`deleteOneIndex` | `ViewFilter`/`View`/`Field`/`Index` | table entry, live case not run | code path shared |

Wrapper selections such as `createOneObject(...){ object{ id } }` are **not** reference-valid — the
reference resolves the mutation to `Object` directly — so the six `selection::tests` documents that
used the wrapper now select the result fields directly, and the previous
`object_wrapped_mutation_payloads_are_not_subfield_validated` test is replaced by
`mutation_payload_selections_are_validated_against_the_result_type` (`selection.rs:3490`).
`deleteView`/`destroyView`/`destroyViewFilter`/`destroyViewSort`/`deleteWebhook(id:)` stay outside
`is_validated_root` (`selection.rs:2578`) because the port returns payload wrappers there.

**Nested registry children.** The `Object` entry in `TYPE_REGISTRY` had an empty children tuple, so
`object(id:…){ fields{ edges{ node{ bogus } } } }` validated nothing below `Object`. Filled with the
types the reference names: `fields`→`ObjectFieldsConnection`, `fieldsList`→`Field`,
`indexMetadatas`→`ObjectIndexMetadatasConnection`, `indexMetadataList`→`Index`,
`searchFieldMetadataList`→`SearchField`; `ObjectFieldsConnection`/`FieldEdge`/`IndexEdge` and their
`node` children already existed. `fields{ totalCount }` is rejected on both sides
(`ObjectFieldsConnection` exposes only `edges`/`pageInfo`). Pinned by
`object_children_validate_through_their_reference_connection_types` (`selection.rs:3431`).

**Probe method.**

```
python3 rust/tools/validation-probe-rest.py reference http://127.0.0.1:3001 /tmp/blr/reference-unauth4.json
python3 rust/tools/validation-probe-rest.py port      http://127.0.0.1:3119 /tmp/blr/port-unauth4.json
python3 rust/tools/front-doc-sweep.py /tmp/blr/validation-registry.json \
        /tmp/blr/ref-noauth.json /tmp/blr/port-noauth.json --docs /tmp/blr/front-docs-endpoint.json
python3 rust/tools/build-validation-artifact.py /tmp/blr/reference-unauth4.json /tmp/blr/port-unauth4.json \
        /tmp/blr/prior.json <OUT.json> /tmp/blr/front-doc-sweep-ep.json
```

The second server on `:3119` runs the lane binary with `NODE_PORT` + `NUDGE_FRONTEND_DIST`
(`/tmp/blr-server.env`, DB `blr_probe_fresh` on 5433, redis 6380). `front-doc-sweep.py` now takes
one endpoint per document (`path@/graphql`, default `/metadata`), so records-plane documents no
longer look like metadata rejects; the routing list is generated from the dispatch arms in
`handlers.rs` by `/tmp/blr/build-front-docs.py`. Both sides ran with no credential
(`credential: "none"` is recorded in the artifact).

Evidence: `parity/backend/validation-probe-2026-12-01.json` (`summary` 171 match / 89 differing /
12 one-sided, 17 `/rest` rows, `front_document_sweeps` 47 shipped documents, prior lane table kept
under `server_validation_lane`), plus `/tmp/blr/reference-unauth4.json`,
`/tmp/blr/port-unauth4.json`, `/tmp/blr/front-doc-sweep-ep.json`,
`/tmp/blr/reference4.json` (authenticated reference capture, hints present),
`/tmp/blr/port-3119.log`.

Shipped-document sweep: 30 both-accept, 10 both-reject-identical, 6 REF-ONLY-REJECT,
1 both-reject-different, **0 PORT-ONLY-REJECT**.

Grouped causes of the 89 differing rows: 69 auth wording (§1 Residuals), 9 port-extension roots
deliberately left permissive, 6 enum-quoted literals, 4 Boolean-vs-payload, 1 `/rest` malformed-JSON
ordering, plus the 12 one-sided rows the probe marks REFERENCE-only or PORT-only on purpose
(`commandMenuItems.valid`, `destroyViewFilter.valid_id`, `createOneObject.data_arg`, …).

**Tests.** `selection::tests` 37 cases (no DB), `metadata::api::` 154 cases with
`NUDGE_TEST_BASE_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/postgres
TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15`. Added here:
`requests_without_a_credential_lose_every_validation_suggestion`,
`variable_coercion_errors_keep_their_suggestions`,
`only_the_suggestion_clause_between_spaces_and_a_question_mark_is_cut`,
`boolean_roots_reject_a_selection_before_their_arguments`,
`object_children_validate_through_their_reference_connection_types`,
`mutation_payload_selections_are_validated_against_the_result_type`,
`an_empty_bearer_scheme_leaves_the_metadata_request_credential_less` (`api.rs`), and the three
analytics discriminator cases in `collections.rs`.

**Code pointers.** `selection.rs:31` `TYPE_REGISTRY`, `:841` `ROOT_FIELDS`, `:893`
`ROOT_TYPE_TEXTS`, `:955` `ARG_SPECS`, `:2299` `without_suggestion`, `:2319` `hide_suggestions`,
`:2578` `is_validated_root`, `:2583` `validate`, `:2637` `response_status`; `metadata/api.rs:209`
validation dispatch, `:215-219` suggestion strip, `:656` `has_bearer_token`;
`metadata/api/handlers.rs:1816` `track_analytics`.

**Residuals (open, not done here).**
1. Auth error wording: reference `Missing authentication token` vs port
   `Missing authorization header` (`auth/middleware.rs:451`, `auth/workspace_lifecycle.rs:1492`).
   Auth is not an owned file in this lane; 69 artifact rows. Closed by `feature/server-auth-surface`
   (`8800d61`, `6f1c3cb`, `164f5c3`), see the credential contract table further down this file.
2. Quoted enum literals: the parser folds a bare enum name and a quoted string into the same JSON
   string (`graphql.rs:737`), so the port answers
   `Value "BOGUS" does not exist in "ViewType" enum.` where graphql-js answers
   `Enum "ViewType" cannot represent non-enum value: "BOGUS".`, and *accepts*
   `viewTypes:["TABLE"]` where the reference rejects it. Closing it needs a value-kind the
   serde_json-based `Value` cannot carry, i.e. a change in the runner-side representation.
3. No `Unknown type "X".` / `Variable "$y" is never used in operation "V".` rules: `TYPE_REGISTRY`
   covers 50 object types, not the reference's whole type universe, and reference introspection is
   disabled for the credential state these probes run in. Silent acceptance today. Premise corrected
   and the permission tree tabled by `feature/server-auth-surface` (`316e433`): introspection works
   for an authenticated caller, which is how the 50 → 62 entries were derived.
4. Front documents the reference rejects but the port serves: `DestroyViewInput` /
   `DestroyViewFilterInput` / `DestroyViewSortInput` + `destroyView{ id }` wrapper
   (`front-app/src/records.rs:746`, `:749`, `:751`), `commandMenuItems(paging:filter:)` args
   (`records.rs:62`), `currentUser{ timeZone dateFormat }` (`settings.rs:31`, `auth.rs:461`), and
   `recordPermissions` which has no server handler at all
   (`record_merge.rs:30`). These are schema/frontend surfaces, not validator settings.
5. Ordering with a presented-but-invalid credential: the reference fails auth before validation
   (`Token invalid.`), the port validates first, and `has_bearer_token` therefore keeps the hints
   for a token the reference would never resolve. Tied to the same auth coupling as §1.
6. Legacy roots `views`/`viewFields`/`viewFilters`/`viewSorts` stay dispatchable
   (`handlers.rs:143`, `:158-160`) while the reference answers
   `Cannot query field "views" on type "Query".`; removal is an ops-shape change, not validation.
   Closed by `feature/server-auth-surface` (`694af8a`, `9b070cc`, `97a60ca`).
7. `isPrivate` is declared in the port's `CreateViewInput`/`UpdateViewInput`
   (`selection.rs:1494`, `:1884`) and rejected by the reference.
8. `/metadata` introspection (`__schema`/`__type`) is unsupported on the port, which answers
   `GraphQL introspection has been disabled…` in both credential states; the reference answers that
   only to a credential-less request and gives a token holder the full schema
   (`parity/backend/subscription-refusal-reference-2026-12-02.json`,
   `parity/backend/metadata-operation-kind-2026-12-02.json`).

**Gates.**

```
cargo fmt --all
NUDGE_TEST_BASE_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/postgres \
TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15 \
CARGO_TARGET_DIR=/tmp/blr-target cargo test -j 2 -p nudge-server --bins metadata::api::
CARGO_TARGET_DIR=/tmp/blr-target cargo clippy -j 2 --bins --tests -p nudge-server -- -D warnings
```

### Empty-state residual pairs closed (2026-12-01, feature/empty-state-residuals)

Lane worktree off main b843521; owns `crates/front-app/src/record_empty_state.rs`,
`crates/front-app/assets/empty-states.css` and the capture tools only. Re-captured the
reference (authed origin `ws-17jjf9u2…localhost:3001`, refreshed
`rust/parity/ui/empty-state-reference-empty-2026-12-01.json`/`.png` plus the aggregates pair,
now including a parallax probe) and the port (second server on :3057 serving the lane's
trunk bundle; `rust/parity/ui/empty-state-nudge-empty-2026-12-01-after.json`/`.png`,
`…-aggregates-…-after.json`, and the six-state sweep `…-{plain-empty,no-match,deleted-view,
permission-denied,remote-table,load-failure}-2026-12-01-after.json`). Pair comparator:
`rust/tools/compare-empty-state-pairs.py` (flattens both `emptyState` trees positionally and
compares every captured style key, attribute, box and text).

Before, on the committed 2026-12-01 captures: 6/14 node pairs clean, 16 diffs across 7 pairs
(root width attr missing, computed width 1220px vs 1219px, root height 749 vs 812, box.x 220
vs 221, both img `src` paths, button `tabindex`, icon span `aria-hidden`, svg `width`/`height`
14 vs 24, content/description width cascade). After: **12/14 node pairs clean**, the
remaining 2 are the img `src` mount path (below). Closed in `record_empty_state.rs`:

- button carries `tabindex="0"`, the icon span `aria-hidden="true"`, and the icons render
  `width`/`height` 24 attributes (`size=24`), with `empty-states.css:90` still pinning the
  rendered 14px, matching the reference's attribute/rendered split;
- the root now sets the measured inline width plus the `width` attribute via
  `bind_empty_state_width` (`NodeRef::on_load`, parent `clientWidth`, window resize listener),
  replicating upstream `width={scrollWrapperHTMLElement?.clientWidth}`
  (`RecordIndexEmptyState.tsx`); root box now measures x=221 1219x812 on both sides, so the
  2026-12-01 geometry deltas (749 height, 1220 width, box.x 220) do not reproduce and the
  content/description cascades match (609.5px description width);
- the moving placeholder image now gets `--parallax-x`/`--parallax-y` from window
  `mousemove`/`touchmove` and document `mouseleave` (`bind_placeholder_parallax`, upstream
  formula `(client / inner) * 2 * 2 - 2` with `PARALLAX_OFFSET_IN_PX = 2`); the capture probe
  reports byte-identical strings on both sides: `0.7777777777777777px`/`-0.6666666666666667px`
  after a synthetic mousemove at (1000, 300), `0px`/`0px` after mouseleave;
- listener lifecycle uses the crate's proven idiom (`Closure::into_js_value` +
  `send_wrapper::SendWrapper` remove handle, the same pattern as `leptos_dom`'s
  `window_event_listener`), registered through `bind_dom_listener` with
  `on_cleanup` removal; `crates/front-app/Cargo.toml` gains the `CssStyleDeclaration`,
  `MouseEvent`, `Touch`, `TouchEvent`, `TouchList` web-sys features and a
  `send_wrapper = "0.6"` dependency.

Gates: `cargo fmt --all` clean, `cargo test -j 2 -p nudge-front-app` 232 passed / 0 failed
warning-free, `cargo check --target wasm32-unknown-unknown` clean.

Residuals, with the file:line that owns them:

1. Both placeholder `src` paths differ (`rust/parity/ui` pair 02/03): the reference serves
   `/images/placeholders/…` while the port serves `/placeholders/…`
   (`record_empty_state.rs` AnimatedPlaceholder URL logic; the mount point is
   `crates/front-app/index.html` copy-dir and the server has no `/images` alias in
   `crates/server/src/routes/mod.rs` frontend_response, both owned elsewhere). The ported
   assets under `crates/front-app/assets/placeholders/` are sha256-identical to the
   reference files.
2. The four other bullets of the 2026-12-01 section above stand unchanged
   (`has_applied_filters` branch key, page-scope aggregates, static caret, loading label) —
   none of them is in this lane's owned files.

Status after the next lane: residual 1 is closed (see the `feature/empty-state-bullets` section
below, pairs now 14/14). Residual 2 stays open, re-checked file by file in that same section.

Environment notes for the next reader: the port capture uses a fresh sign-up workspace
"Empty Residuals" (`empty-residuals@nudge.local`, workspace `109510e3-eb21-4d89-8300-dd01ebcafee8`
in the shared local DB), so the newest-workspace fallback shifts; the `permission-denied`
sweep state now renders the plain add-record variant and `remote-table` renders the
load-failure variant because the fresh admin workspace has no permission denial and no
configured `remoteProbe` — workspace content, not markup (the other four sweep states match
their 2026-12-01 text byte-for-byte). The reference server binary was verified byte-equal on
all server crates between b843521 and local main b9aa31e9 before reuse.

### Empty-state placeholder mount closed, four bullets located (2026-12-01, feature/empty-state-bullets)

Lane worktree off main `ae5b3cc`. Owned: `crates/front-app/src/record_empty_state.rs`,
`crates/front-app/assets/empty-states.css` (untouched — no style was involved) and the capture
tools. One file outside that list changed: the trunk mount line in `crates/front-app/index.html:9`,
which the residual list above already named as "owned elsewhere". It is unavoidable here — the
reference `src` is a URL the browser resolves against the front origin, so parity needs the bytes
mounted under that URL, and no other owned file can put them there.

Node pairs: before **12/14** (committed pair, `tools/compare-empty-state-pairs.py` on
`parity/ui/empty-state-reference-empty-2026-12-01.json` vs `…-nudge-empty-…-after.json`, pairs
02/03 `attr[src]`), after **14/14** with zero diffs. Fresh captures, both sides, same route
`/objects/opportunities`, 1440x900:

- `parity/ui/empty-state-reference-empty-2026-12-01-esb.json`/`.png` (reference
  `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, token re-minted, real form sign-in);
- `parity/ui/empty-state-nudge-empty-2026-12-01-esb.json`/`.png` (lane server on :3070, cwd the
  lane's `rust`, `NUDGE_FRONTEND_DIST` the lane's release bundle, workspace
  `109510e3-eb21-4d89-8300-dd01ebcafee8` — the same workspace as the 2026-12-01 after-capture).

Why the URL is the port's problem and not the harness's: `/images/placeholders/…` is the reference
DOM, not a bundler side effect — `AnimatedPlaceholder` builds `src` from the constant maps
(`ui/feedback/empty-state/components/AnimatedPlaceholder/constants/Background.ts:2-18`,
`DarkMovingImage.ts:2-20`), which are literal paths under Twenty's `public/`. The port had copied
the same bytes to `assets/placeholders` and mounted them at `/placeholders`. The harness selector
was already correct (it walks `img → parent → parent` to `EmptyState.Root` on the reference and
takes `.record-grid-empty` on the port, so both roots are the same node).

Change: `assets/placeholders` → `assets/images/placeholders` (git-tracked rename, 16 files),
`index.html` `copy-dir href="assets/placeholders"` → `href="assets/images"`, and
`record_empty_state.rs` now builds the URLs in `background_url`/`moving_url` with the reference
`/images/placeholders/…` prefix. The move rather than a second copy-dir keeps one mount, and the
port then serves the same path the reference serves.

Measured proof it is a real mount, not an attribute edit: `GET /images/placeholders/background/no_record_bg.png`
on the lane server answers 200 `image/png` 5489 bytes whose sha256 (`b9629c5f975b800808012ffba322b2197989389ec0e569ca7cb5adc6ff269822`)
equals the reference server's answer for the same URL and the upstream `public/` file; the old
`/placeholders/…` URL answers 404. Both `img` nodes report a resolved `currentSrc` in the port
capture, and the parallax probe still reports byte-identical strings on both sides
(`0.7777777777777777px`/`-0.6666666666666667px` after a synthetic mousemove at (1000, 300),
`0px`/`0px` after mouseleave), so the capture tool's `/moving-image/` selector was unaffected.

New regression test `every_placeholder_url_has_a_bundled_asset_under_the_images_mount`
(`record_empty_state.rs`) walks all four `PlaceholderType`s × both schemes, asserts each emitted URL
has a file under `assets/`, and asserts `index.html` still carries the `assets/images` copy-dir —
URL, asset tree and mount can no longer drift apart independently. Both of its assertions were false
before this commit (`assets/placeholders` is the path the rename deleted, and `index.html:9` carried
`href="assets/placeholders"`), so it is not a test that passes on an empty set.

Gates: `cargo fmt --all` clean; `cargo test -j 2 -p nudge-front-app` → 240 passed, 0 failed, no
warning or error lines; the release bundle was built with `tools/build-frontend.sh` and serves the
new path.

The four bullets from the residual list were re-checked against the upstream sources. None of them
is empty-state copy: the copy in `resolve_grid_empty_state` matches upstream string for string for
all six reachable states (`getEmptyStateTitle.ts:7-16`, `getEmptyStateSubTitle.ts:7-16`,
`RecordIndexEmptyState.tsx:70-142`), and the four items live in files this lane may not edit:

1. branch key — `record_index.rs:2454` sets `has_applied_filters` from `applied_filter.get().is_some()`;
   upstream `RecordIndexEmptyState.tsx:43-46` fetches `useFindManyRecords({objectNameSingular, limit: 1})`
   with no `filter` argument (`useFindManyRecords.ts:41`, `:73`) and branches on `totalCount === 0`
   at `:114`, so the count is unfiltered. Divergence: filtered view over an object with zero rows →
   reference "Add your first X", port "No X found". Patch shape: `GridEmptyStateInput` gains
   `total_count`, `resolve_grid_empty_state` branches on `input.total_count == 0`, and
   `record_index.rs:2454` passes `total_count.get()` (the signal exists at `record_index.rs:746` and
   is in scope inside the `grid_empty_state` closure at `:2410`).
2. page-scope aggregates — `record_aggregates.rs:338` reduces over the current page; upstream
   `record-table-footer/hooks/useAggregateRecordsForRecordTableColumnFooter.tsx:38` recomputes
   `requestFilters` from the active filter groups/filters and asks the server. Needs a per-column
   aggregate query (server surface plus `record_aggregates.rs`).
3. static caret — `record_aggregates.rs:397` renders `span.record-aggregate-caret` with no menu;
   upstream has `RecordTableColumnAggregateFooterAggregateOperationMenuItems.tsx` plus
   `useViewFieldAggregateOperation.tsx` for per-view persistence. Needs a dropdown in the footer.
4. loading label — `record_index.rs:2892` renders the text `Loading records...` inside a
   `.record-grid-empty` node. Upstream renders nothing while the table is initially loading
   (`RecordTable.tsx:102-105` returns `null`) and shows skeleton row slots once the columns exist
   (`RecordTableRowSlot.tsx:28-32` → `RecordTableRowVirtualizedSkeleton`); the page-level
   `RecordIndexSkeletonLoader.tsx` is a route fallback, not this branch. Porting means deleting the
   label and adding the row slots plus their CSS.

Found while auditing, previously unlisted: the port has no counterpart for the not-shared empty
state. Upstream `RecordIndexEmptyStateNotShared.tsx` is gated above the grid — `RecordIndexContainer.tsx:46-51`
when the view has non-readable fields, `RecordIndexContainerGater.tsx:81` when the object is not
shared. Its DOM is `EmptyState.Root` **without** the `width` prop (so no inline `width` attribute,
unlike the six states compared here), `AnimatedPlaceholder type="notShared"`, no button. Copy:
title `View not shared` / `Object not shared`; description
`This view uses sorting|filtering on field "<label>" on "<object>" which is not accessible.` /
`This view uses sorting|filtering on object "<object>" which is not accessible.` /
`You don't have access to this object.` (`getNonReadableViewFieldSubTitle.ts:6-21`). The
`not_shared` placeholders are not bundled either — the port ships 16 of the reference's 64
placeholder files (the four record-index types × four theme directories), so this item needs both
the assets and a gate in `record_index.rs`.

Environment notes for the next reader: a DEBUG `trunk build` emits a 177 MB wasm that the browser
never mounts under headless CDP — `tools/build-frontend.sh` (release, 4.2 MB) is what answers the
capture; the lane server env is `/tmp/esb-server.env` (port 3070) and the port token was minted
with `POST /auth/login-token` + `POST /auth/tokens` (`/tmp/esb-mint.py`), which needs the
`workspaceId` in both bodies; the reference DB was not written.
### App-header band + drawer header close-out (feature/app-header-band lane, 2026-12-01)

Closes the two shell-band residuals: open item 11 of the Experience leaf section (the +48 px
app-header offset on settings) and residual 1 of the drawer-content section (the header band).
Owns only `crates/front-app/src/layout.rs`, `crates/front-app/assets/drawer-tabs.css` and
`tools/capture-settings-leaf.mjs`/`tools/diff-settings-leaf.mjs`. `style.css`, `settings.rs` and
`settings-leaf.css` are untouched.

Measurement setup. Reference is the read-only Twenty 2.61.0 at
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (login through the form, no writes). The lane
bundle is a debug `trunk build` of this worktree served by a second read-only `nudge-server` on
`NODE_PORT=3061` with `NUDGE_FRONTEND_DIST`, sharing `/tmp/nudge-server.env` and the
`nudge_ui_parity` database, token minted by `tools/mint-drawer-token.py` against `:3061`. Settings
node map via `tools/capture-settings-leaf.mjs` (`LEAF_MAX_NODES=900`) + `tools/diff-settings-leaf.mjs`
over `{profile, community, experience}`; drawer band via `tools/measure-drawer-geometry.mjs`
(1440×700) + `tools/compare-drawer-regions.py` (tolerance 8). Artifacts:
`parity/settings/leaf/{reference,nudge}-settings-*.{json,png}` + regenerated `leaf-diff.{md,json}`,
`/tmp/apphdr-ref-drawer.{json,png}`, `/tmp/apphdr-port-drawer2.{json,png}`, and the two region JSONs.

**1. App-header band offset (the +48 group) — gone.** The port stacked two content-column bands on
every `/settings*` route: the global `.app-header` (`style.css:301` grid row 1, 48 px) plus the page's
own `.settings-page-header` pushed to y=48 inside `.workspace-main` (row 2). The reference renders a
single content-column header at y=0..48 and page body from y=72 (reference `Appearance` heading y=72;
`/tmp/apphdr-ref-drawer.json` `appBar` on `/objects/people` = `s11skfdf` 0..48, reference settings
topBar `s11skfdf` x=221 y=0). Fix: a route class `is-settings-view` on `.workspace-shell`
(`layout.rs:258`, driven by the existing `is_settings_tab` memo) and two rules under
`@media (min-width: 769px)` (`drawer-tabs.css:106`, `:110`) that hide `.app-header` and span
`.workspace-main` to `grid-row: 1 / -1`, so the settings content starts at the reference y. Records
route is unchanged — its app-header still fills the 0..48 band (port `/objects/people` appBar is still
`app-header` y=0 w=1220, so the records content stays at y=48 = reference).

Measured (settings node map, uniform +48 y-delta group):

| route | +48 nodes before | after | settings topBars before | after |
| --- | --- | --- | --- | --- |
| experience | 44 | 0 | app-header@0 + settings-page-header@48 | settings-page-header@0 |
| profile | (band present) | band gone | app-header@0 + settings-page-header@48 | settings-page-header@0 |
| community | (band present) | band gone | app-header@0 + settings-page-header@48 | settings-page-header@0 |

Experience leaf anchors: `Appearance` 120 → 72 (ref 72), `Light` 240 → 192 (ref 192), `Calendar start
day` 1056 → 1008 (ref 1008). The remaining profile deltas (4 nodes, negative: -7394, +43) and community
deltas (14 nodes, negative: -342, -184) are content/scroll-driven (port pages carry 34/14 nodes against
the reference fixtures' 586/24), not the header band; they are outside the experience leaf's 49/49
pairing.

**2. Drawer header band (node-for-node).** Re-measured the reference header band live. Reference:
switcher pill x=8 y=9.5 154×28 r=16, avatar 12×15.5 16×16 **r=4** workspace-tinted, name "My Workspace"
93.33, chevron x=137.33 w=16; then two 24×24 r=16 icon-14 `color(p3 .4)` actions — Search x=162 and
Collapse sidebar x=188 (order Search→Collapse), `strockt` actions container 162..212. The port already
matched on node count, order, positions, sizes, radius and icon colour (the drawer-content lane). The
one geometry gap: the port's chevron `svg` flex-shrunk to **14.09 px** wide (reference 16) because the
fixed 154 px pill let the longer `"Nudge workspace"` literal crowd it out. Fix: ellipsis-truncate the
switcher name and pin the chevron (`drawer-tabs.css:139` `> span:not(.workspace-avatar)` min-width 0 +
overflow ellipsis, `:147` `svg { flex-shrink: 0 }`); `title="Search"` added to the search action
(`layout.rs:288`) so it carries a tooltip like the collapse action and the reference. After: chevron is
16.0 px. Header-band pixel delta (reference `/tmp/apphdr-ref-drawer.png` vs port, tolerance 8) fell
14.98 % → **10.34 %**, drawer column 2.76 % → 2.45 %, and the tab strip / row-1 / edge bands stayed
0.00 % (no regression). The tab strip and Opened/Workspace sections from the drawer-content lane are
untouched.

Residuals, with the file:line that owns them (all outside this lane's markup or fixture-bound):

1. The remaining 10.34 % header band is workspace-name text: the port literal `"Nudge workspace"`
   (`layout.rs:282`) vs the reference fixture `"My Workspace"`, and the seed-derived chevron x (port
   142 vs ref 137.33, both 16 px) — same open item as drawer-content residual 1, converging only when
   the name comes from `currentUser` metadata (server-side), not a CSS change.
2. Avatar tint: reference workspace avatar samples a seeded `color(p3 .975 .866 .904)`, the port keeps
   flat `--t-background-tertiary` (`.945`) — Twenty's `WorkspaceAvatar` seed is a separate port, and the
   initial glyph differs ("N" vs "M") anyway.
3. `rows rest` 2.38 % and `section 2` 0.50 % unchanged (port lists its real object rows under Workspace,
   the reference fixture's Workspace section is empty) — the sanctioned fallback, drawer-content
   residual 2.

Gate: `cargo fmt --all` clean; `cargo test -j 2 -p nudge-front-app` 239 passed / 0 failed, zero
warnings; `trunk build` (wasm, the served target) succeeds warning-free. Note: `cargo build -p
nudge-front-app` on the host target fails with a pre-existing `queries overflow the depth limit`
(leptos wasm CSR bin — reproduced byte-for-byte on unmodified main, unrelated to this lane).
### Kanban board visual parity (feature/kanban-visuals lane, 2026-12-01)

Reference availability: `rust/tools/kanban-ref-views.py` mints a workspace-scoped token on
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and prints `views by type:` for the parity
workspace; it reports `NO_KANBAN_VIEW` — that workspace has no KANBAN view, so no board
pixels exist on the reference. Nothing was created there (read-only rule). The geometry
proof for this section is therefore upstream source plus a reproducible extractor.

Tools added in this lane:

1. `rust/tools/upstream-kanban-geometry.mjs` → `rust/parity/kanban/upstream-reference.json`:
   16 component blocks and 7 exported constants (Linaria `styled` blocks), each with
   `file`/`line`, read from
   `twenty-2610/packages/twenty-front/src/modules/object-record/record-board`,
   `…/record-board/record-board-column`, `…/record-board-card`, `…/record-card`,
   `…/record-group` and `…/views/utils` (the brief's `modules/record-board` path does not
   exist at 2.61.0).
2. `rust/tools/capture-kanban-board.mjs` → node-pair JSON + PNG per board
   (`rust/parity/kanban/port-before.json`, `port-after.json`, `port-after-pages.json`,
   `port-after-dark.json`, `port-final.json`):
   board, per-lane box/style/header tree/lane chip/count badge/cards container/card tree/
   card heights/load-more, plus a `cardAppear` sample that clicks Load more and records the
   first new card's `opacity`/`transform`/`animation-name` on every animation frame for
   1200 ms.
3. `rust/tools/diff-kanban-geometry.mjs` → resolves every upstream rule through the token
   files (`twenty-ui/src/theme/theme-light.css` vs `crates/front-app/assets/tokens-light.css`,
   998 shared tokens, 0 differing) and compares against the captured computed styles. The tool
   scores 29 property pairs. Current readings: `port-before.json` (main `ae5b3cc`) 9 ok /
   20 deltas, `port-after.json` / `port-after-pages.json` / `port-after-dark.json` /
   `port-final.json` `GEOMETRY_MATCH` with `tokenValues total=998 differing=0`. Those captures
   were re-taken after the header-band correction described below; `port-after-chips.json` (and
   the first `port-after.json` reading) predate it and score 1 delta on the band.
   `port-final.json` is the 5-lane opportunity capture taken from the bundle rebuilt once
   `assets/record-board.css:25` was back to `height: 40px`.

Port side, this branch:

- `crates/front-app/src/record_views.rs:612` `board_group_tag` maps the group value to the
  select option's `color` (metadata `field.options[].color`, already parsed by
  `record_views.rs:590` `select_option`) and to the upstream Tag variant rule of
  `record-group/components/RecordGroupChip.tsx:41-44` — colour name →
  `--t-tag-background-<name>`/`--t-tag-text-<name>` (`Tag.tsx:40-50`), no colour → transparent
  background with `--t-font-color-secondary`, no matching option → the `outline` variant
  (`Tag.module.scss:33`: 1 px dashed `--t-border-color-strong`, `Tag.module.scss:29` medium
  weight). `record_views.rs:1247` emits `data-tag` and the inline custom properties; the
  CSS reads them at `assets/record-board.css:42-65`. Colors with anything but lowercase ASCII
  are dropped so the value cannot form a CSS declaration.
- `assets/record-board.css:19-30` lane header band: the port renders one header per column
  (there is no separate sticky header row), so that element carries the upstream band —
  `StyledHeaderContainer` `height: 40px` (`RecordBoardHeader.tsx:8-21`), which
  `RecordBoard.tsx:57` renders above the columns, so the first card starts at y = 40. The
  header *cell* inside that band is `StyledColumn` with `padding: spacing[2]`
  (`RecordBoardColumnHeader.tsx:88-104`) around a `StyledHeader` at `height: 100%`
  (`:39-47`), i.e. 40 − 8 − 8 = **24 px**, which is also its tallest control (the aggregate
  LightButton, `Button.module.scss:52` with the `sm` default from `LightButton.tsx:18`), not
  the 20 px Tag (`Tag.module.scss:13`). Both nodes are scored: `laneHeaderBandHeight` on the
  header element and `laneHeaderRowHeight` on `.record-kanban-header-left`. The band height is
  duplicated as the card `scroll-margin-block-start` (`assets/record-board.css:104`).
- Card structure from the earlier commit on this branch: `record_views.rs:277`
  `board_card_header`, `:302` `board_card_rows`, `:315` `BOARD_SKELETON_CARD_COUNT`,
  `:1374-1375` header/body split, `:1296` `data-dragging`; CSS `assets/record-board.css:90-164`
  (card `border-radius: var(--t-border-radius-sm)` = 8 px, padding 0, gap 0, header 32 px with
  `8/8/4` padding and `transition: padding ease-in-out 160ms`, body `0 8px 8px 10px` gap 2 px,
  field rows 16 px / max-width 156 px) against `RecordCard.tsx:8-17`,
  `RecordCardHeaderContainer.tsx:8-17`, `RecordCardBodyContainer.tsx:7-9`,
  `RecordBoardCardBody.tsx:95`.

Open measurement tasks:

1. No-value lane chip has no live pixel: the port fixture groups Opportunities on `stage`,
   which is `NOT NULL` in the parity DB, and `views/utils/mapViewGroupsToRecordGroupDefinitions.ts:70-74`
   drops an unknown select value on a non-nullable field, so a `No Value` column cannot be
   produced there. The outline branch is covered by `record_views.rs:2179`
   `board_group_tag_maps_option_colors_to_tag_tokens` and by
   `RecordGroupChip.tsx:41` + `Tag.module.scss:33`; it still needs a relation-grouped board
   (nullable `company`) capture to be measured.
2. Lane header hover actions are not ported: `RecordBoardColumnHeader.tsx:49-73`
   (`StyledHeaderActions` max-width 0 → `spacing[14]`, opacity, `animation.duration.fast`)
   and the two `LightIconButton`s at `:271-295` (More options, Add new). The port header
   renders chip + count only (`record_views.rs:1247-1248`).
3. Column resize and per-view width are not ported: `RecordBoardColumnHeader.tsx:299`
   (`RecordBoardColumnResizeHandler`) and `record-index/hooks/useLoadRecordIndexStates.ts:376-381`
   (`clampRecordBoardColumnWidth(view.kanbanColumnWidth ?? 200)`, bounds 150/400 from
   `RecordBoardColumnMinWidth.ts:1`/`RecordBoardColumnMaxWidth.ts:1`). The port ships the
   `--record-board-column-width` hook (`assets/record-board.css:8-12`) with the 200 px default
   only, so a stored `kanbanColumnWidth` is ignored until something sets that variable.
4. Count badge vs aggregate dropdown: upstream renders `RecordGroupAggregateDropdown`
   (`RecordBoardColumnHeader.tsx:258-268`), which shows the configured aggregate value and is
   absent when no aggregate is set; the port always renders the lane record count
   (`record_views.rs:1248`, `.record-kanban-count`). Pixel geometry matches (24 px control)
   but the content rule and the dropdown affordance do not.
5. Card checkbox reveal is not ported: `RecordCard.tsx:41-55` collapses `.checkbox-container`
   (`max-width: 0`, `opacity: 0`, `transition: all ease-in-out 160ms`) and opens it to
   `spacing[6]` on hover/selection; `:57-63` does the same for `.compact-icon-container`.
   The port card has no such nodes (`record_views.rs:1374-1380`), and its focus affordance
   (`assets/record-board.css:127-139`, inherited from `assets/style.css:557-560`) is
   port-specific: upstream has no `:focus-visible` ring on the board card.
6. Empty-lane height is a port fallback, not upstream: `assets/record-board.css:86`
   (`min-height: 120px`, inherited from `assets/style.css:554`) keeps a drop target in an empty
   column. Upstream stretches lanes instead — `StyledColumnCardsContainer`
   (`RecordBoardColumnCardsContainer.tsx:12-16`) has no min-height, and the `spacing[4]` bottom
   padding sits on `StyledNewButtonContainer` (`:18-20`) rather than on the cards container
   (`assets/record-board.css:87`). The column height comes from `RecordBoard.tsx:20-33`
   (`min-height: 100%`/`calc(100% - spacing[2])`), which needs a definite height on the board
   container owned by `record_index.rs`/`layout.rs` (outside this lane).
7. Card appear animation: the extractor found no appear keyframe for board cards at 2.61.0
   (`keyframes appear`, `withRecordAnimation`, `ANIMATION_DURATION` do not exist under
   `twenty-2610/packages`); the only card motion is the two 160 ms hover transitions in item 5
   (`RecordCard.tsx:47,59`). The port's `cardAppear` sample (5 lanes, 11 cards in the first
   lane) shows the first fetched card at `opacity: 1`, `transform: none`,
   `animation-name: none` from its first frame — that agrees with upstream having no appear
   animation, and the remaining animation gap is item 2 (`animation.duration.fast` header
   reveal).
8. Reference pixel capture of a real kanban board is still open: it needs a KANBAN view on the
   parity workspace, which requires explicit approval to provision. Until then the board
   verdict in this file rests on the upstream extractor, not on reference pixels.

Environment notes: the port capture ran against a second server on `127.0.0.1:3011`
(`NODE_PORT=3011`, `NUDGE_FRONTEND_DIST` pointing at this worktree's
`crates/front-app/dist`, DB `nudge_ui_parity` on `127.0.0.1:5461`, redis `6380/7`), bundle
rebuilt with `trunk build --release` and `-j 2`. The first rebuild in this lane used
`CARGO_TARGET_DIR=/tmp/nudge-target-kanban-visuals`, which the lane brief ruled out (keep disk
use low, delete the target when done); it is 4.6 GiB and still on disk, so it is the first thing
to delete once this lane merges. The `height: 40px` rebuild behind `port-final.json` used it; the
worktree default `rust/target` holds the native test build. The token file is
`/tmp/nudge-kanban-port-token.json` (workspace-scoped, `ACCESS_TOKEN_EXPIRES_IN=3600`). No
reference data was written and no credentials are recorded here.

#### Header band correction and hotkey regression check (2026-12-01, same lane)

What was re-measured, and what disagreed with the section above:

1. A later edit in this lane had set `.record-kanban-header` to `height: auto` +
   `min-height: var(--t-spacing-6)` (`assets/record-board.css:19-31`), which renders the band at
   24 px. A browser probe read `header: 24` while the scored `port-after.json` (captured minutes
   earlier) read 40 — the artifact predated the edit. Against
   `RecordBoardHeader.tsx:8-21` the band is 40 px, so cards would have started 16 px early and
   `boardHeaderOffset` (`diff-kanban-geometry.mjs:129`) would have been the only remaining
   evidence of the 40 px row. `height: 40px` + `z-index: 10` restored, bundle rebuilt
   (`trunk build --release`, 58 s), and all three captures re-taken from the served bundle:
   header row 40 px, `headerH=40` in every lane of `port-after.json` (5 lanes),
   `port-after-pages.json` (1 lane) and `port-after-dark.json` (4 lanes). `port-final.json`
   (5 lanes, same bundle) scores `GEOMETRY_MATCH` too. The captures taken while the band was
   24 px (`port-after-chips.json`, `port-after-opportunities.json`) and the three zero-lane
   captures (`port-*-companies.json`, `port-after-people.json`, where the board node never
   rendered because those objects default to the table view) are removed, so every artifact
   committed here describes the 40 px band.
2. The single `laneHeaderHeight` check compared the band node against the inner row's 24 px, so
   it could not pass together with the band reading. Split into `laneHeaderBandHeight` (40) and
   `laneHeaderRowHeight` (24, measured on `.record-kanban-header-left` through the captured
   header tree) at `diff-kanban-geometry.mjs:93-94`. `laneHeaderRowHeight` passing needs no
   markup change: the inner row is already 24 px because the count control is
   `block-size: var(--t-spacing-6)`.
3. `draggedCardOpacity` reported `port=null` for a rule that exists: `declared()` escaped the
   selector a second time, so `.record-kanban-card\\[data-dragging="true"\\]` became a literal
   backslash plus a character class and matched nothing in the CSS text
   (`diff-kanban-geometry.mjs:120-124`). Passing the plain selector reads the declaration.
   With both tool corrections the score is 29 pairs, `GEOMETRY_MATCH` (0 deltas) on light,
   light-pages and dark, and `tokenValues total=998 differing=0` for both themes.

Hotkeys (the brief requires the kanban-hotkeys lane behaviour to survive this port). The first
probe was invalid, not the feature: it dispatched a synthetic
`new KeyboardEvent('keydown', { key: 'ArrowRight' })`, and arrows only act while a move is armed
(`record_views.rs:1327` handles `(Some(active), "ArrowLeft" | "ArrowRight")`; the arm key is
Space at `:1317`), so nothing could happen. Re-probed with real CDP
`Input.dispatchKeyEvent` keyDown/keyUp pairs against the served bundle, reading
`data-focused`, `aria-grabbed`, `.record-kanban-card-keyboard-active`, the
`.record-kanban-sr-only[role="status"]` live region and the per-lane card counts
(`/tmp/nudge-kanban-hotkeys2.mjs`, `/tmp/nudge-kanban-hotkeys3.mjs`,
`/tmp/nudge-kanban-hotkeys4.mjs`, `/tmp/nudge-kanban-announce.mjs`):

| step | reading |
| --- | --- |
| `focus()` on first card | `data-focused=true`, `document.activeElement` is the card |
| Space | `aria-grabbed=true`, 1 `.record-kanban-card-keyboard-active`, status `Picked up KBLANE extra 10. Use the left or right arrow key…` |
| ArrowRight ×2 | status `…will move to Screening.` then `…will move to Meeting.`; `aria-grabbed` stays true, no card movement |
| ArrowLeft on the first column | no target change (nothing left of `NEW`), arm kept |
| Escape while armed | `aria-grabbed=false`, active class gone, status `Cancelled moving KBLANE extra 10.` |
| Space → ArrowRight → Space | lane counts move (`SCREENING 2 → 3`, then `3 → 4` in a second pass) — the write reaches the server |
| arm on another card while one move is active | ignored by the per-card guard (`record_views.rs:1313-1315`); status keeps the first card's pickup text |
| `x` / `shift+x` / `ctrl+a` / `Escape` on a clean board | 1 selected / 1 / 19 / 0 selected; Escape also clears focus |
| ArrowDown unarmed | focus moves from card `0-0` to `0-1` (`record_views.rs:1062-1079`) |
| already-in-column commit | status `KBLANE extra 10 is already in New.` (`record_views.rs:986`) survives 2.5 s |

Residual this measurement added to the open list:

9. The cross-column commit announcement is not observable. Success text is written at
   `record_views.rs:1010-1012`, immediately before `on_drop_success.run(())` (`:1014`), and a
   40 ms-sampled probe shows the board node disappears about 1 s after the commit
   (`cards=0`, `NO-NODE`) and returns with a fresh empty live region — `keyboard_status` is a
   per-component-instance signal (`record_views.rs:961`), so the re-render replaces it with `""`.
   The cancel and already-in-column paths, which do not trigger that refresh, are observable in
   the same samples. Closing it needs either the status lifted above the re-rendering component
   (owned by `record_index.rs`, outside this lane) or the post-drop refresh deferred past the
   announcement; neither is a CSS/markup change.

Two more entries for the open list above:

10. The band is not a separate sticky row: upstream renders one header row above the columns
    (`RecordBoardHeader.tsx:8-21`/`:23-32`, mounted by `RecordBoard.tsx:57`) with
    `&.header-sticky { position: sticky; top: 0 }` and `z-index: 10` (`RecordBoardHeader.tsx:15-20`),
    with the class toggled on and off by `RecordBoardStickyHeaderEffect.tsx:15-27` (mounted by
    `RecordBoardEffects.tsx:13`, rendered at `RecordBoard.tsx:54`) once the
    `ScrollWrapper` scrollTop leaves 0, so the lane titles stay visible while the cards scroll;
    the port emits the header inside each
    column (`record_views.rs:1245`) and the same `--record-board-column-width` variable is the
    only thing keeping the two rows in sync. Upstream has a dedicated constant for that sync,
    `RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH = 17`
    (`record-board/constants/RecordBoardColumnPaddingAndBorderWidth.ts:1`). A separate sticky row
    belongs to the board container owned by `record_index.rs` (outside this lane).
11. Aggregate over the group, not over the loaded page: upstream feeds the 24 px control from
    `RecordIndexGroupAggregatesDataLoader` (`RecordBoardHeader.tsx:29`) and renders it through
    `StyledAggregateDropdownContainer` with an `inert` state when no aggregate is configured
    (`RecordBoardColumnHeader.tsx:116`, used at `:258-268`); the port's number is the lane's record count from the
    records it already has (`record_views.rs:1248`), so a `count`/`sum` aggregate over a group
    larger than the fetched page needs a query the port does not issue.
### Record filter/sort popover parity (feature/record-filters-sort lane, 2026-12-01)

Measured live: reference `ws-17jjf9u2…:3001/objects/people` (real Twenty 2.61.0) against a
bundle built from this worktree and served on a second server (`NODE_PORT=3127`,
`NUDGE_FRONTEND_DIST`, token seeded per origin). Captures in `rust/parity/ui/filters-sort-*`
(`capture-filters-sort.mjs`, compared by `diff-filters-sort.mjs`).

Reference popover shape (ground truth):

- Filter popover: a fixed 322px panel anchored under the trigger — header `Filter`, a search
  input (`Search fields` placeholder), a `Visible fields` list (Name, Emails, Created by,
  Company, Phones, Creation date, Job Title, Linkedin), a `Hidden fields` list (Avatar, Avatar
  File, Deleted at, ID, Last update, Updated by), a `Search any field` row and an `Advanced
  filter` row; choosing a field reveals an operator menu with human labels (`Contains`, …) and a
  value editor. 196 DOM nodes.
- Sort popover: header `Sort`, an `Ascending`/`Descending` direction control, and the same
  Visible/Hidden field lists, each field a clickable row. 146 DOM nodes.
- Filter/Sort/Options toolbar triggers: `padding 0 8px`, `border 1px solid transparent`,
  `border-radius 16px`, height 24px, `color` font-secondary; while the popover is open the
  trigger gets `background rgba(0,0,0,0.078)` and keeps the secondary text colour (not accent).

Port shape before this lane:

- Filter: an inline full-width `form.record-filter-bar` (`record_index.rs:2621`) with a search
  input, per-rule `select`/`select`/`input` rows (`record_index.rs:353` `FilterRuleRow`), an
  `Add filter` button and an `Apply` button — 8 DOM nodes. The operator `select` renders the raw
  wire strings (`eq`, `contains`, …) as labels (`record_index.rs:440`).
- Sort: a `select.record-sort` (`record_index.rs:2559`) with four canned options (`Name A-Z`,
  `Name Z-A`, `Newest first`, `Oldest first`) — 6 DOM nodes.

Ported in this lane (owned files only):

- `crates/front-app/assets/record-filters.css` (new, imported last in
  `crates/front-app/index.html`) overrides `.record-index-toolbar-button` to
  `padding 0 var(--t-spacing-2)`, `border 1px solid transparent`, `border-radius 16px`, and
  `.record-index-toolbar-button[data-active]` to `color var(--t-font-color-secondary)` +
  `background color(display-p3 0 0 0 / 0.078)` (same background on `[data-active]:hover`),
  replacing the prior accent-blue active state. The `data-active` flag tracks the popover-open
  state (`record_index.rs:2774`, `record_index.rs:2777`), which matches the reference
  open-highlight; an applied filter leaves the trigger plain on both sides (consistent with
  `UI_PARITY.md:1206`).

Node-pair / computed-style result (`diff-filters-sort.mjs`):

- Filter trigger (closed): 6/10 props matched → 10/10 after.
- Sort trigger (closed): 6/10 → 10/10.
- Filter trigger (open/active): 4/10 → 10/10.
- Popover interior node pairs unchanged: filter 8 (port) vs 196 (reference), sort 6 vs 146 — the
  interior is DOM/copy, not style, so CSS cannot move these counts.

Residuals, with the file:line that owns them (all in `crates/front-app/src/record_index.rs`,
outside this lane's ownership — the popover DOM and copy are not in `record_filters.rs` /
`record_order.rs`, which hold only the filter/order-by logic):

1. Filter popover structure: field-list popover (header, `Search fields`, Visible/Hidden field
   rows, `Search any field`, `Advanced filter`) vs the inline `form.record-filter-bar`
   (`record_index.rs:2621`) and `FilterRuleRow` (`record_index.rs:353`).
2. Sort popover structure: field-list popover + Ascending/Descending toggle vs the four-option
   `select.record-sort` (`record_index.rs:2559`, options `record_index.rs:2614`).
3. Operator labels: the port shows wire strings (`eq`, `contains`, …) because `FilterRuleRow`
   renders `operator.as_str()` as the option text (`record_index.rs:440`); a human-label method
   on `FilterOperator` would be dead code until `record_index.rs` consumes it.
4. Field list contents: the reference enumerates visible + hidden fields; the port's operator
   allow-list is metadata-driven (`record_filters.rs:94`) but the popover never lists fields.

Gates: `cargo fmt --all` clean; `cargo test -j 2 -p nudge-front-app` 239 passed / 0 failed,
warning-free. No Rust source changed (the owned logic modules needed no consumable edit); the
lane's code change is the new CSS plus its `index.html` import.

Environment notes: the port after-capture uses a private second server on `:3127` over the
shared `nudge_ui_parity` DB (same APP_SECRET as `/tmp/nudge-server.env`), stopped by PID after
capture; `:3000` was left running and untouched. Reference auth is the live welcome-form flow
(`capture-filters-sort.mjs`), token re-minted with `/tmp/ref-login.py`.
## Live create-record panel measurement (2026-12-01)

Evidence: `parity/ui/create-dialog-reference-2026-12-01.{json,png}` (Twenty 2.61.0, workspace
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, 1440x900, opened from the grid's "Add New" row and
closed without submitting — the reference DB was never written) and
`parity/ui/create-dialog-nudge-{before,after}-2026-12-01.{json,png}` (`before` = main ae5b3cc
served on :3000, `after` = this branch's Trunk dist served on :3006 through
`NUDGE_FRONTEND_DIST` against a private cluster). Tools: `tools/capture-create-dialog.mjs` walks
the open panel and records every descendant's tag/class/aria/testid/text/rect plus sixteen
computed properties, the resolved design tokens, the field and label lists, the button labels and
the `::before`/`::after` of the shortcut hint; `tools/diff-create-dialog.mjs` pairs the two trees
through named geometry/class probes and reports per-pair deltas.

Node pairs (reference 49 nodes / port before 28 / port after 73):

| | reference | port before | port after |
| --- | --- | --- | --- |
| pairs / clean / deltas / unpaired | — | 3 / 0 / 3 / 29 | 31 / 27 / 4 / 1 |
| panel | `aside` 400x900, flex column, bg p3 1 1, border-left 1px p3 .922 | `div` 500x900, `--t-side-panel-width` 500px, strong shadow | `div` 400x900 at x 1040, border-left p3 .922, shadow cleared |
| body layer | `div` position absolute, inset 0, z-index 1, 399x900 | `.t-dialog-body` static, padding `0 24px 24px` | absolute inset 0 z-index 1, 399x900 |
| shell | `div` flex column, overflow visible | absent | `.record-create-shell` flex column height 100% |
| header | 48 px, gap 16 px, padding `0 8px`, bg p3 .988, font-size 15.99 px | 48 px row, gap 4 px, no header shell wrapper | 48 px, gap 16 px, `0 8px`, bg .988, 15.99 px |
| title chain | four nested flex rows (375x24 → 117x24), 13 px / 600, gap 4 px, `h3` + `div` | `h3` + `span` in two wrappers, 15.99 px inherited | five-node chain, `h3.record-create-title-heading > div.record-create-title`, 13 px / 600 |
| chip | 24x24, bg p3 0 0 / .039, radius 8 px, glyph `tabler-icon-user` 16 px | 24x24 chip, glyph `tabler-icon-building-skyscraper` | glyph `tabler-icon-user` 16 px |
| header actions | 28x24, gap 4 px, empty leading child + close button | 24x24, close button only | 28x24 with `padding-inline-start: 4px` |
| body / scroll | 399x852 overflow auto → flex column, visible | single scrolling `.t-dialog-body` | `.record-create-content` 399x852 → `.record-create-scroll` |
| form | `div` 399x811, column, gap 16 px, padding 16 px, overflow auto | `form` with gap/padding on the panel body | `form` 399x811, gap 16 px, padding 16 px, overflow auto |
| fields list | `div` 367 wide, column, gap 12 px, height 0 (no configured fields) | 8 rows | 8 rows, 367x384, gap 12 px |
| footer | `div` 399x41, padding `8px 12px`, bg .988, border-top 1px .945 | `.t-dialog-footer` flex, gap 8 px, padding `0 24px 24px` | 399x41, `8px 12px`, bg .988, border-top .945 |
| actions | 375x24, gap 8 px, flex-end | same box | 375x24, gap 8 px, flex-end |
| kebab | 24x24, bg p3 0 0 / .02, border p3 0 0 / .039, glyph 16 px | 24x24 | MATCH |
| create button | 118.69x24, bg p3 .276 .384 .837, border p3 0 0 / .039, padding `0 8px` | 59.41x24 (icon/label/hint stacked), pale accent | 118.69x24, accent9 background from `style.css:38` |
| button content | 100.69x16, gap 4 px | no `.t-button-content` rule at all | 100.69x16, gap 4 px |
| shortcut hint | 33.28x16, gap 6 px, margin-inline-start 4 px, opacity .5, `::before` 1x8 currentColor, content 26.28x16 | 26.28x16, no separator slot | 33.28x16 with the 1x8 separator |

Shape lives in `crates/front-app/src/record_index.rs:2978` (shell), `:2979` (header shell),
`:3018` (body layer), `:3019` (scroll), `:3103` (hint `data-variant="button"`),
`crates/front-app/assets/create-form.css` (new file, imported at
`crates/front-app/index.html:95`) and the glyph resolution in
`crates/front-app/src/record_index.rs:3221`, which now reads the object's `icon` id first and
falls back to `object_icon(name_singular)` — the same idiom `layout.rs:40` uses.

Validation behaviour measured on the port only (the reference form has no fields and its DB is
read-only, so no reference submission was attempted):

1. Empty submit through the Create button: accepted. The panel closes and rows appear (the grid
   count went 5 → 7 across two empty submits); no required-field error exists because
   `record_field_editor.rs:179` emits no `required`.
2. `not-an-email` in Primary email, Create button: blocked. `input.validity.typeMismatch` is
   true, the form is not `novalidate`, `button.willValidate` is true and
   `form.checkValidity()` fails, so the submit event never fires — the count stays and the panel
   stays open with no in-panel message (only the browser's native bubble).
3. `not-an-email`, ⌘⏎: reaches the server. The form's keydown handler
   (`record_index.rs:3023`) calls `submit_create` directly, bypassing constraint validation, and
   the panel-level alert (`record_index.rs:3034`) renders
   `graphql returned 1 error(s): Invalid string value 'not-an-email' for email field`.

Gates: `cargo fmt --all` clean, `cargo test -j 2 -p nudge-front-app` 239 passed / 0 failed
warning-free, `cargo clippy -j 2 -p nudge-front-app --all-targets` clean.

Residuals, with the file:line that owns them:

1. `panel root` pair: the reference's root node is the 400 px side-panel wrapper (it writes the
   live width into `--side-panel-width` on the document element, which the grid reflows by); the
   port's root is the fixed `.t-dialog-viewport` (1440x900, `align-items: stretch`,
   `justify-content: flex-end`, `overflow: auto`) and `--side-panel-width` is undefined in the
   port. Owned by `crates/front-app/src/side_panel.rs` / `layout.rs` /
   `crates/front-app/assets/style.css:588`, none of them in this lane.
2. `panel shell` pair: tag `aside` → `div`. The reference renders a semantic `aside`; the port's
   `Modal` (`crates/front-ui/src/components/dialog.rs`) emits `div[role=dialog]`. Geometry,
   background and border already match.
3. `header actions` pair: `padding-inline-start: 4px` (`create-form.css:139`) versus the
   reference's empty leading `div` plus 4 px gap. The 28x24 box is identical; the port does not
   emit dead markup for it.
4. `fields list` pair: 367x0 (reference) versus 367x384 (port) — the reference workspace's People
   create form has zero configured fields (`inputs 0`, `labels 0` in its captured HTML), so
   field-row typography, labels and editor geometry cannot be node-paired against this instance.
   A reference workspace with a configured record-creation form is provisioning the reference DB
   and needs approval.
5. Keyboard/click paths disagree on validation (`record_index.rs:3023`): the ⌘⏎ handler submits
   without `form.requestSubmit()`, so it skips the constraint check that blocks the button.
6. The transport error Display prefix in `crates/front-core/src/client.rs:73`
   (`graphql returned {} error(s)`) reaches the panel verbatim through `record_index.rs:3034`;
   the reference shows a per-field message instead of a panel-level alert. `client.rs` is not
   owned by this lane.
7. Token comparison is identical except `--side-panel-width` (see 1) and leading-zero formatting
   (`0.92rem` vs `.92rem`), which is serialization, not value.

Environment notes for the next reader: the port capture needs `prefers-color-scheme` emulated as
`light` — a re-authenticated reference session falls back to the system appearance and renders
the dark token set otherwise, which invalidates every colour comparison (`capture-create-dialog.mjs`
now pins it for both sides). The lane server runs on `NODE_PORT=3006` with
`NUDGE_FRONTEND_DIST` pointed at the worktree dist, a private cluster at
`/tmp/nudge-pg-create-form` (127.0.0.1:5447, db `nudge_create_form`) and redis 6380; a scratch DB
left over from a different `APP_SECRET` fails sign-up with `no encryption key matches the
envelope key id` and has to be recreated.
    (`RecordBoardColumnHeader.tsx:116`, used at `:258-268`); the port's badge is a group total from
    a dedicated count query (`load_record_group_counts`, `records.rs:385-409`, threaded as
    `group_counts` → `column.count` at `record_views.rs:845` and read at `:1201`), so the number is
    not capped by the fetched page — what is missing is the configurable aggregate (`count`/`sum`/
    `avg`) and the `inert` state that dropdown carries.

#### Re-capture on the rebuilt parity Postgres (2026-12-01, same lane)

The shared harness Postgres on 127.0.0.1:5444 was rebuilt during this lane, so every artifact above
was re-measured against the current infrastructure. Two separate failures had to be separated first:

1. The first three runs threw at `capture-kanban-board.mjs:41` with
   `localStorage unavailable after retries at chrome-error://chromewebdata/` — the lane server had
   taken a shutdown signal, so Chrome was on an error page, not on the app. Nothing to do with the
   bundle.
2. After the restart the run threw at `capture-kanban-board.mjs:126` with
   `no board node found … ready=false`. A page-text read showed the reason the board node never
   appeared: `operator does not exist: workspace_9zfymvgimu7cwnmi03o8ihpll.opportunity_stage_enum =
   text at line 644`, and a direct GraphQL probe confirmed the split — the unfiltered
   `opportunities(first: 5)` query returns rows, the same query with
   `filter: { stage: { eq: "NEW" } }` returns `INTERNAL_SERVER_ERROR`. The kanban lane fetch is
   exactly that filtered query, so the view cannot render.
   The lane server was the 30 Nov `target/release/nudge-server`; the same two queries against the
   build serving 127.0.0.1:3000 (built 1 Dec, same `main` source) both succeed. This is the
   stale-binary trap already recorded above (`UI_PARITY.md:2388`), and the enum-vs-text comparison
   lives in the server's filter SQL generation, which this lane does not own — no front-end change
   is implied by it.
   Not a fixture problem: `information_schema` reports `stage` as `USER-DEFINED /
   opportunity_stage_enum` in both the lane database and the shared `nudge_ui_parity` schema
   `workspace_2190d9uoeg8tjf8kgv258ik1y`, so the fresh-build behaviour is the reference point.

Fix used for the re-measurement, chosen over compiling: the 1 Dec debug binary from the repository
checkout was copied to `/tmp/nudge-server-kanban-recheck` and started on 127.0.0.1:3011 against the
lane database with the lane's own env file (its `PG_DATABASE_URL` user was repointed to the rebuilt
cluster's role). No Rust source changed in this re-check, so the `cargo fmt` / `cargo test -j 2 -p
nudge-front-app` verdict is the one carried by the merged commit, not a new run. The served bundle is
`rust/crates/front-app/dist` (built 19:05) and a rule-by-rule containment check of
`assets/record-board.css` against `record-board-761767672c5fc418.css` reports
`rules_in_bundle_missing=0`, so the pixels below are this branch's CSS. `d2d129b` is an ancestor of
`main` and `git diff main` over the owned source files is empty, so the served bundle is this
branch's source; the only change in this re-check is the capture tool's workspace handling.

Fixture and identity, all re-read from the running infrastructure rather than from this document:
the lane workspace is `a8a69e48-545f-4796-8a43-f9a318db4dd9` (schema
`workspace_9zfymvgimu7cwnmi03o8ihpll`), seeded with the reference row (Bob Diaz,
`bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, `createdAt 2026-11-28T16:44:12.635Z`) plus 30 opportunities
(`NEW=14 SCREENING=4 MEETING=4 PROPOSAL=4 CUSTOMER=4`). The shared parity workspace is now
`225e7928-607e-438c-b6c2-950a7b675206` and carries 0 opportunities, which is why the lane kept its
own database instead of seeding the shared one. `aa77ebe9-93b9-421f-9b26-90f16b9043af` no longer
exists; the capture tool now refuses to run without a `workspaceId` in the token file instead of
falling back to an id (`capture-kanban-board.mjs:9`, `:21`, `:43`).

Artifacts (all five lanes rendered, `ready=true`, board width 1204 px at 1440×900):

| artifact | theme | pairs | verdict | tokens |
| --- | --- | --- | --- | --- |
| `port-recheck.json` | light | 29 (1 skip) | `GEOMETRY_MATCH` | 998, differing=0 |
| `port-recheck-pages.json` | light | 29 (1 skip) | `GEOMETRY_MATCH` | 998, differing=0 |
| `port-recheck-dark.json` | dark | 29 (1 skip) | `GEOMETRY_MATCH` | 998, differing=0 |

Key readings, identical across the three: lane width 200, header band 40, inner header row 24,
count control 24, chip 20 (`content-box`, 8 px inline padding), card 138 px tall, card header 32,
field row 16 with `max-width: 156`, dragged-card opacity 0.3, `scroll-margin-block-start: 40`. The
one `skip` is `noValueChip` (this fixture has no NULL-stage row). With `NEW=14` above the 10-row
page the badge reads `14` while the lane paints 10 cards plus `Load more`, which is the aggregate
shape item 11 describes and is why that item's port-side wording needed correcting.

Appear-on-fetch timing from the same runs (real button click, `requestAnimationFrame` sampling):
light first new card at 64 ms and dark at 63 ms, `opacity` already `1` in that first sample,
`animationName: none`, `transitionDuration: 0s` — no ramp on either theme. The first light run
reported `no lane offers load-more, so the appear-on-fetch path is not exercised` because the
sentinel had already consumed the button by the time that probe started; the timing evidence is
therefore carried by `port-recheck-pages.json` and `port-recheck-dark.json`.

One caveat for `rust/tools/seed-parity-fixture.py`, which the batch note points lanes at: it signs up
through `creds["origin"]` (`/tmp/nudge-parity-creds.json` → `http://127.0.0.1:3000`, read 2026-12-01)
but inserts the fixture into the `<database>` argument, so any `<database>` other than the one
`:3000` is bound to (`nudge_ui_parity`) provisions a workspace in the shared database while writing
the row into a schema no running server reads, and no token file is then usable for that database.
This lane therefore seeded its own database the same way the tool does — `/auth/sign-up` for the
fixture constants, then the `person` insert — against a lane-owned server, and dropped it afterwards.

## Live motion-token measurement (2026-12-01, animation-tokens lane)

Full tables, sources and harness notes:
[`parity/ui/animations-token-inventory-2026-12-01.md`](parity/ui/animations-token-inventory-2026-12-01.md).
Evidence: `parity/ui/animations-reference-2026-12-01.json` (reference live computed styles +
selector probes), `parity/ui/animations-port-3000-2026-12-01.json`,
`parity/ui/animations-port-before-control-2026-12-01.json`,
`parity/ui/animations-port-after-fixes-2026-12-01.json`.
Scanner: `tools/scan-motion-tokens.py` (upstream/port source inventory, re-run reproduces the histogram). Capture:
`rust/tools/capture-motion-tokens.mjs` (added `--probe` selector set and `--settle`).

The 2026-11-30 audit's premise ("upstream interaction transitions cluster at 0.14s-0.2s with
plain `ease`") is a `twenty-website` artifact: counted over
twenty-front/twenty-ui/twenty-shared, `0.2s` and `0.14s` occur zero times. The app-side
cluster is 150ms (49), 300ms (45), 100ms (13), 120ms (8), 75ms (5), 160ms (3), 500ms (3),
180ms (2). No easing token exists upstream; one transition token exists
(`--t-clickable-element-background-transition`, `theme-light.css:76`) with no component
consumer, and the port already carries it (`tokens-light.css:73`).

Owned-file changes: `style.css:278` dead `transition: all` removed from `.auth-input`
(computed `all 0s` before and after; reference auth inputs are untransitioned), and seven
`[data-animation="…"]` alias rules in `animations.css:489-495` (shimmer, caret, checkmark,
empty-state, float-in, modal, side-panel) realigned to the durations/easings of the upstream
rules captured in the same file. A/B on the same binary and database: 62 measured motion
instances before, 62 after, zero (property, duration, easing) differences - the edits correct
dead and not-yet-consumed declarations, they do not change rendered motion.

Everything else in the owned files already matches the upstream source rule-for-rule
(`Button.module.scss:47`, `Switch.module.scss:17,57`, `Collapsible.module.scss:6,14,21`,
`TableRow.tsx:38`, `SidePanelForDesktop.tsx:49`, `Dialog/Popover/Select/Tooltip.module.scss`,
`EmptyState.tsx:6`, `Skeleton.module.scss:23`, `Avatar.module.scss:87`) and the live reference
values, so no duration or easing was rewritten there.

Gate on `4d9a095`: `cargo fmt --all` clean, 0 warnings, `nudge-front-app` 241/0 and
`nudge-front-ui` 168/0 (`cargo test -j 2`).

Open items (not this lane's files, listed with the reference value it must reach):

1. `assets/drawer-tabs.css:179,240` - `background 0.15s ease` on `.drawer-header-button` and
   `.drawer-section-action`; both are Buttons upstream, `background 0.1s ease`
   (`Button.module.scss:47`), measured on the reference header button probe.
2. `assets/drawer-tabs.css:79` - `.drawer-tab-label { width 0.3s ease-in-out }`; the reference
   has no label width transition and animates `background, color, gap` at `ease`
   (`animations-reference-2026-12-01.json`, `/objects/people:command-menu`).
3. `assets/record-table.css` / `assets/parity-cells.css` - missing the cell transition
   `background-color 0.12s ease-out` (`.seaqonp`, `animations.css:360`), the single largest
   live gap: 40 reference elements.
4. `assets/icon-states.css` - missing `opacity .1s` on the hover-revealed action icon
   (`div.icon.s19ruk3m`, 4 reference elements; `RecordTableCellDragAndDrop.tsx:30`).
5. `assets/empty-states.css:38` - `.record-grid-empty-placeholder-moving` has a
   `transform 0.3s ease-out` that the reference does not show.
6. `assets/style.css:605` - `.command-menu-panel` slides with
   `cubic-bezier(0.42, 0, 0.58, 1)`, an easing that appears nowhere in upstream app code;
   the value is pinned by `crates/front-app/src/main.rs:170`, so closing it needs a Rust test
   edit, outside this lane's write scope.
7. `assets/style.css:419` - `.merge-progress-spinner` (`merge-spin .8s linear infinite`) is
   bespoke; upstream has no counterpart, and the ported equivalent would be `.t-progress-ring`
   (`style.css:516`).
8. `assets/style.css:592` - `.side-panel-resizer` carries no transition. Upstream animates the
   grabber bar (`ResizeHandle.module.scss:90,106`, `duration(fast)` on
   `background-color`/`transform`), but the port has no bar element and the reference exposes
   no such element on the record side panel, so there is nothing measured to align to yet.
9. Keyframe coverage: each of the 53 names in the 2026-11-30 audit's "Genuinely missing" block
   was re-checked as an `@keyframes <name>` definition - 0 hits in `twenty-front/src`,
   `twenty-ui/src`, `twenty-shared/src`, 53 hits in `twenty-website/src`/`twenty-docs`, so the
   set is out of scope for this port. (Name-substring counts are not admissible: `rowIn`
   matches 67 app files, `headerIn` 2.) The app-side keyframe set is complete in
   `animations.css` (89 `@keyframes`, asserted by `crates/front-app/src/main.rs:96`).

### Records-plane follow-ups: empty-state branch, aggregate dropdown, loading skeleton, kanban header row (feature/records-plane-followups lane, 2026-12-01)

Closes the four open tasks the empty-state-bullets section left at `UI_PARITY.md:2720-2737`
(branch key, page-scope aggregates, static caret, loading label) plus the missing sticky header
row the kanban-visuals section noted at `UI_PARITY.md:2885`. Owns only `record_index.rs`,
`record_aggregates.rs`, `record_empty_state.rs`, `record_views.rs`, three new CSS files
(`record-skeleton.css`, `record-aggregate.css`, `record-kanban-header.css`) imported from
`index.html:98-100`, and this document. `settings.rs`, `layout.rs`, `side_panel.rs`,
`record_field_editor.rs`, `hotkeys.rs` and every server file are untouched.

Line references below are for the lane's committed code (`d7f70a6`/`7651c86` plus this section's skeleton-test +
live-capture follow-up); every cited `record_*.rs` line sits before the test module, so the appended test shifts
none of them. Reference side is read-only
(`ws-17jjf9u2…:3001`); the reference database was not written.

**Item 1 — empty-state branch keyed on the UNFILTERED total.** Before: `record_index.rs` set
`has_applied_filters` from `applied_filter.get().is_some()`, so a filtered view over an object that
does have rows showed "No X found". Reference branches on an unfiltered `useFindManyRecords({limit:1})`
`totalCount === 0` (`RecordIndexEmptyState.tsx:43-46`, `:114`). After: an object-wide count signal
`object_total_count` (`record_index.rs:780`) is filled from an unfiltered fetch
`load_record_total_count(&token, &object, None, &cancellation)` (`record_index.rs:1091`, `None` = no
filter), written at `record_index.rs:1142` and passed into the grid as `total_count` (`:2498`);
`resolve_grid_empty_state` branches on `input.total_count == 0` (`record_empty_state.rs:112`) →
"Add your first {label}" (`:120`) else "No {label} found" (`:135`), "No records found" fallback (`:84`).
Reference empty state live-captured (`/tmp/empty-state-reference-empty-ref-followups.json`). Port branch
exercised by `record_empty_state.rs:502` (Person), `:537` (Workflow), `:561`, `:690`. Port also live-captured
against the seeded fixture (`/tmp/followups-caps/empty-state-nudge-empty-followups-port.json`, `/objects/companies`
= 0 rows): the grid shows "Add your first Company" / "Use our API or add your first Company manually" / "Add a
Company", so the unfiltered-total == 0 branch fires with no filter applied — the old `applied_filter.is_some()`
mis-branch is gone.

**Item 2 — group-level aggregates: COUNT is group-level, value operations stay page-scoped (server dependency, PARTIAL / OPEN).** The footer offers the per-field operation menu (item 3) and writes the chosen operation. Plain `Count` already reports the filtered/group total the caller passes, not the loaded-page length: `AggregateOperation::Count => format_count(total_count.max(0))` (`record_aggregates.rs:383`), pinned by the test `a_count_reports_the_filtered_total_not_the_loaded_page` (`:663`); so it tracks the group even when the page holds fewer rows than the group. The value-based operations still reduce over the `records` slice handed in (`total = records.len()` at `:288`): `CountUniqueValues` (`:303`), `CountTrue/False` (`:319`/`:325`), `Min/Max` (`:331`), `Sum/Average` (`:376`/`:378`), `PercentageEmpty/NotEmpty` (`:301`/`:302`) — because the record transport the front-app reads exposes per-row field values only for the current page plus a group `totalCount`. Upstream instead asks the server for a group-wide aggregate (`useAggregateRecordsForRecordTableColumnFooter.tsx:38`, `RecordIndexGroupAggregatesDataLoader`). The server crate has aggregate/group machinery (`crates/server/src/query/runner/aggregate.rs`, `crates/server/src/query/runner/group_by.rs`), but the list path consumed by the footer does not surface a per-field group aggregate in its response; wiring that end-to-end is a server-side change outside this lane's file ownership. Recorded partially closed: `COUNT` matches the group, the value operations remain page-scoped pending that server surface. Host gate for the lane: 250 passed / 0 failed / 0 warnings on this section's final commit (`d7f70a6` → `7651c86` → skeleton test + live-capture follow-up); the +1 over the prior 249 is `the_loading_state_renders_skeleton_rows_instead_of_a_text_label`.

**Item 3 — static caret replaced by the operation dropdown, reference a11y.** Before: the footer cell
rendered a bare caret with no menu. Upstream footer cell is a button that opens an aggregate-operation
menu (`RecordTableColumnAggregateFooterAggregateOperationMenuItems.tsx`, `useViewFieldAggregateOperation.tsx`).
Reference aggregate footer captured live (`/tmp/empty-state-reference-aggregates-ref-followups.json`):
8 `role="button"` footer nodes, each `tabindex="0"` + `aria-haspopup="dialog"` + `aria-expanded="false"`,
populated texts `Calculate`, `Unique of Emails0`, `Empty of Phones100%`, `Earliest of Creation date3 days ago`
(the trigger is a base-ui `data-base-ui-click-trigger` button nested inside `footer-cell`). After:
`record_aggregates.rs` builds `operation_menu_items` (`:161`), renders the `Menu` in a `record-aggregate-menu`
container (`:542-545`, `MenuPlacement::TopStart`), and the cell is now `role="button"` / `aria-haspopup="dialog"` /
`aria-expanded` toggle (`:558`/`:560`) — the port puts the trigger role directly on the `record-aggregate-cell`
span rather than nesting a base-ui button, which is the same exposed a11y contract. Port live-captured against the
seeded fixture (`/tmp/followups-caps/empty-state-nudge-aggregates-followups-port.json`, 211 people): exactly
8 `record-aggregate-cell` nodes all `role="button"` / `aria-haspopup="dialog"` / `aria-expanded="false"`, with the
**same** per-column texts in the same order (`Calculate` / `Unique of Emails0` / (empty) / (empty) /
`Empty of Phones100%` / `Earliest of Creation date3 days ago` / (empty) / (empty)) — a 1:1 match to the reference.
The footer test was updated to the reference roles — `role=cell` count 4 → 2 (checkbox + trailing only), and it now
asserts `role=button` count 2 plus a guard that every `record-aggregate-cell` carries `aria-haspopup="dialog"`; menu
content tests at `:942`/`:954`. The test change tracks the measured reference, it does not relax an invariant.

**Item 4 — loading text replaced by skeleton rows.** Before: `record_index.rs` rendered the literal
"Loading records…" inside `.record-grid-empty`. Upstream shows skeleton row slots for the virtualized window
once the columns exist (`RecordTableRowSlot.tsx:28-32` → `RecordTableRowVirtualizedSkeleton`; `ROW_SLOT_COUNT=240`
is the pooled slot count, only the visible window binds a skeleton → ≈24 at the 900 px capture height with
`RECORD_TABLE_ROW_HEIGHT=32`). After: the label is gone; the port renders `record_table_skeleton_row`
(`record_index.rs:724`, row class `:727`, block `:742`) inside a `.record-loading.record-table-skeleton-host`
(`:2931`) sized `RECORD_TABLE_SKELETON_ROW_COUNT * ROW_HEIGHT` (`:2935`, loop `:2936`).
`RECORD_TABLE_SKELETON_ROW_COUNT = 20` (`:154`) at `ROW_HEIGHT = 33` (`:153`) — the port is not virtualized, so it
fills a fixed 20-row host that matches the reference's viewport-driven count at the capture height; `ROW_HEIGHT=33`
is the desktop-pixel lane's settled value (32 px row + 1 px grid origin), not changed here. Skeleton CSS:
`record-skeleton.css`. The render is pinned by the new test
`the_loading_state_renders_skeleton_rows_instead_of_a_text_label`, which asserts the host contains exactly
`RECORD_TABLE_SKELETON_ROW_COUNT` `.record-table-skeleton-row` nodes, each `aria-hidden="true"`, a
`.record-skeleton-block` placeholder, `aria-busy="true"` on the table, and that no "Loading records" text survives.
A live browser skeleton-count probe against the release bundle is not captured: the host is gated on
`loading && !columns.is_empty()`, and on the seeded local dataset the metadata→rows window is too brief to sample
reliably, so the rendered-DOM test is the durable proof (viewport-window row count remains a documented residual).

**Item 5 — one sticky header row above the columns.** Before: the lane title was emitted inside each
column (`record_views.rs`), so there was no single sticky header band. The reference has no kanban view
in the parity workspace, so the design is proven from upstream source: `RecordBoardHeader.tsx` renders
one sticky header row and `RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH = 17`. After: `record_views.rs`
hoists the titles into a single `.record-kanban-header-row` (`:1197`) above `.record-kanban-body`
(`:1216`), sets the shared `--record-board-column-inset` to `RECORD_BOARD_COLUMN_PADDING_AND_BORDER_WIDTH`
= 17 (`:923`) so header cells align to columns, and `.record-kanban-header-row` is `position: sticky`
(`record-kanban-header.css`). Test `the_lane_titles_live_in_one_row_above_the_columns` (`:2761`) asserts
header-row count == 1, no per-column `<header class="record-kanban-header">`, and header-row ordered before
body. Source-derived for the reference (the parity workspace has no kanban to capture), but the port is
live-captured against the seeded fixture (`/tmp/followups-caps/kanban-port.json` + a fresh DOM probe of
`/objects/opportunities` = 15 rows across 5 stages): exactly **1** `.record-kanban-header-row` (computed
`position: sticky; top: 0px; z-index: 10`, height 40 px) reading "New 3 · Screening 3 · Meeting 3 · Proposal 3 ·
Customer 3", and the 5 stage columns live in a separate `.record-kanban-body` (the `.record-kanban` board's only
children are an sr-only span + the body div — no per-column header). The board root carries
`--record-board-column-inset: 17px`.

**Environment note for the next reader (this session).** The `.worktrees/` directory is being actively
reaped by the multi-lane orchestrator: this lane's worktree under `.worktrees/records-plane-followups`
was destroyed twice mid-session (git metadata and `rust/` removed by an external prune), which cost an
uncommitted a11y edit (re-applied and committed as `7651c86`) and a cold rebuild. The lane was
relocated to a non-contended path (`.lanes/records-followups`). The final gate ran on the worktree's own
`rust/target` (`cd rust && cargo fmt --all && cargo test -j 2 -p nudge-front-app --bins`, warning-free),
honouring the "worktree's own `rust/target`, never `/tmp`" instruction. For the port-side live captures a
release bundle was built (`tools/build-frontend.sh`; a debug bundle is too large to mount under headless CDP)
and served on `127.0.0.1:3070` against a freshly-seeded database copy `nudge_fp3` on the rebuilt 5444
Postgres; the token was minted with `python3 rust/tools/seed-parity-fixture.py nudge_fp3` (→ `/tmp/nudge-token-mine.json`),
so the workspace id is never hardcoded. Items 1/2/3/5 were captured live against that server (JSON + PNG under
`/tmp/followups-caps/`); item 4's skeleton window is too brief to sample on a fast local fetch and is pinned by
the rendered-DOM test instead.
### Credential wording, type registry and the legacy metadata roots (2026-12-01, feature/server-auth-surface)

Lane worktree `.worktrees/server-auth-surface`, branch `feature/server-auth-surface`. Commits:
`8800d61` (`crates/server/src/auth/**`, `query/entry/rest.rs`), `694af8a`
(`crates/server/src/metadata/api/handlers.rs`), `164f5c3` (`query/entry/graphql.rs`). The
reference was probed read-only at `http://127.0.0.1:3001` with
`rust/tools/auth-credential-probe.py` (80 cases over `/metadata`, `/graphql`, `/rest`); the port
was probed the same way against a lane build on `:3131` seeded from `nudge_ui_parity`.

**Credential contract, measured per surface.** The same `AuthError` renders differently on each
surface, so the mapping stays per-surface instead of moving into `auth/error.rs`:

| credential state | reference `/metadata` | reference core `/graphql` | reference `/rest` |
| --- | --- | --- | --- |
| no header | `Missing authentication token` UNAUTHENTICATED/UNAUTHENTICATED, bare-string `userFriendlyMessage`, `data: null` | `Authentication required` UNAUTHENTICATED/UNAUTHENTICATED + `{id: z+7x/s}` | 403 `FORBIDDEN_EXCEPTION` "Missing authentication token" |
| non-Bearer header, empty bearer | same as no header | `Authentication required` | 403 `FORBIDDEN_EXCEPTION` |
| Bearer, not a JWT | `Token invalid.` UNAUTHENTICATED/UNAUTHENTICATED + `z+7x/s` | `Token invalid.` (auth layer message kept) | 401 `UNAUTHENTICATED` "Token invalid." |
| verifiable token, disallowed or unknown `type` | `Invalid token` FORBIDDEN/INVALID_JWT_TOKEN_TYPE + `{id: XyOToQ}` | `Invalid token` + `XyOToQ` | 403 `INVALID_JWT_TOKEN_TYPE` |
| verifiable token, identity claim missing | `Invalid token type` FORBIDDEN/INVALID_JWT_TOKEN_TYPE + `XyOToQ` | same | 403 |
| ACCESS/PLAYGROUND token without a user claim | `User not found` UNAUTHENTICATED/USER_NOT_FOUND | same | 401 |
| APPLICATION token without a principal | `Application not found` UNAUTHENTICATED/APPLICATION_NOT_FOUND | same | 401 |
| expired token | `Token has expired.` UNAUTHENTICATED/UNAUTHENTICATED + `z+7x/s` | same | 401 |

Probe rows matching the reference moved 23/80 → 65/80 across the three commits with no row lost
(`rust/parity/backend/auth-reference-probe-2026-12-01.json` diffed against
`auth-port-probe-2026-12-01-before.json` / `auth-port-probe-2026-12-01-after.json`, verdict table in
`auth-probe-verdict-2026-12-01.json`).

**Legacy metadata roots dropped (`694af8a`).** `views`, `viewFields`, `viewFilters`, `viewSorts` are
not reference roots — live probe:
`Cannot query field "views" on type "Query". Did you mean "field", "fields", or "getViews"?`
GRAPHQL_VALIDATION_FAILED, and `Cannot query field "createFieldMetadata" on type "Mutation". Did
you mean "createFileUpload"?`. The reference carries the same data on
`getViews`/`getViewFields`/`getViewFilters`/`getViewSorts`, which the frontend already calls
(`crates/front-app/src/records.rs:1416` asserts no document still sends the legacy roots, so there
is no frontend impact). Removing the arms orphaned `list_views`, `list_view_fields`,
`list_view_filters`, `list_view_sorts`, `include_view_groups`, `attach_view_groups`,
`list_ordered_page` and the four `MAX_VIEW_*` caps; the caps moved into the tests module so
`view_paging_honors_frontend_limits_and_enforces_collection_caps` and
`view_paging_rejects_invalid_combinations_consistently` keep their measured numbers. After the
removal every dispatch arm in `handlers.rs` is a root the reference declares (115 measured against
the reference root list), and `ROOT_FIELDS` contains no port-only root.

**Type registry coverage today.** `TYPE_REGISTRY` (`selection.rs:33`) carries 62 entries against
378 reference object types. Comparing each entry's field list with the reference introspection: 0
field mismatches, 0 object types reachable from the registered surface that are not themselves
registered, 318 reference objects the registry never touches, and two entries
(`PageLayoutWidgetPosition`, `WidgetConfiguration`) that are not reference object types at all.
`ROOT_FIELDS` (`selection.rs:1027`) validates 49 roots while `handlers.rs` plus `collections.rs`
dispatch 154, so 64 reference roots are served without payload or argument validation.

**Open tasks.** Line numbers are against the branch tip `3e29bbf`; the metadata-api owner edits
`api.rs` concurrently, so re-check before implementing.
1. `metadata/api.rs:426`, `:428`, `:430` — the `createFieldMetadata`/`updateFieldMetadata`/
   `deleteFieldMetadata` aliases stay in `is_metadata_root_field`, so an alias now falls through to
   the handler default `metadata/api/handlers.rs:244` `Cannot query field "X" on type.` The
   reference names the type and adds suggestions; that gate belongs to the metadata-api owner, not
   to the handlers commit. Closed in the metadata-api owner's uncommitted `api.rs` edit — see "Closes
   two of the open tasks above" below, whose `api.rs` line numbers only hold once that edit lands.
2. `metadata/api.rs:215` — the root gate hardcodes `on type "Query"` even for a mutation document,
   where the reference prints `on type "Mutation"`. Also closed in that same uncommitted edit.
3. `metadata/api.rs:68` `from_auth_error` — `INVALID_JWT_TOKEN_TYPE` reaches the metadata surface
   without `userFriendlyMessage`; the reference adds `{id: XyOToQ, message: "An error occurred."}`
   (4 probe rows). The core surface carries it since `164f5c3`. Closed: the metadata arm now emits the
   descriptor from the shared `auth/error.rs` constants, re-measured live on `2026-12-01` - a
   `Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.notsignature` request answers
   `Invalid token type` / `FORBIDDEN` / `INVALID_JWT_TOKEN_TYPE` / `{id: XyOToQ}` with no `data` key on
   both `/metadata` and `/graphql`, pinned by
   `an_unverifiable_jwt_shape_carries_the_reference_error_occurred_descriptor`.
4. `metadata/api.rs:208` — the port answers a credential-less document with the auth error, while
   the reference validates the document first (`Cannot query field "bogusZzz" on type "User".`)
   (4 probe rows).
5. `query/entry/graphql.rs:3334` — metadata-only roots on the core surface answer
   `Core field "objects" is not implemented by this endpoint` BAD_USER_INPUT with a `data` key; the
   reference answers `Cannot query field "objects" on type "Query".` GRAPHQL_VALIDATION_FAILED with
   no `data` key (4 probe rows).
6. `query/entry/rest.rs:217` — the REST handlers authenticate before parsing the body, so a
   non-JSON payload answers 401/403; the reference body parser wins with 400
   `{"message": "Unexpected token 'n', \"not-json\" is not valid JSON", "error": "Bad Request",
   "statusCode": 400}` (2 probe rows). Matching the message means reproducing the V8 `JSON.parse`
   error text, which is a separate task from the credential wording.
7. `metadata/api/selection.rs:1027` — the 64 served-but-unvalidated roots. Five of them return
   types the registry has no entry for (`User`, `FieldConnection`, `Webhook`, `ValidationRule`,
   `PermissionFlag`), so they need reference introspection entries before they can be validated;
   the rest (`commandMenuItems`, `getRoles`, `getRole`, `frontComponent`, `navigationMenuItem`,
   `commandMenuItem`, `updateManyObjects`, `createViewGroup`, `upsertObjectPermissions`, …) already
   resolve to a registered type and need the root row plus its argument table.
8. Not mirrored on purpose: the reference answers HTTP 500 for a non-JSON `/metadata` body and
   `Unknown token error.` BAD_USER_INPUT/INVALID_INPUT for an ECDSA signature whose byte length is
   structurally invalid (jose throws before the handler). Both stay recorded here rather than
   copied.

**Root removal carried through (`9b070cc`, `97a60ca`, `e8b2dbc`).** The service-level documents that
used the removed roots now call the reference operations: `getViews`, `getViewFields`,
`getViewFilters`, `getViewSorts`, and because those return a plain array rather than a connection,
the `edges`/`node` unwrapping became list iteration over `list_ids`
(`crates/server/src/metadata/api/service.rs:3206`). Two tests went with the machinery they pinned -
`ordered_view_cursors_carry_position_and_continue_without_duplicates` and
`view_handlers_enforce_paging_caps_before_querying` exercised `list_ordered_page`, which the removal
deleted; the same cursor and cap code paths stay pinned for `commandMenuItems`, which still has them.

The `getX` children are not all interchangeable, measured live and recorded in
`parity/backend/view-root-args-2026-12-01.json`: `getViewFields` and `getViewFieldGroups` take
`viewId: String!`, while `getViewFilters`, `getViewSorts`, `getViewGroups` and `getViewFilterGroups`
take an optional `viewId` and answer with the whole workspace list when it is absent - which is what
the removed `viewFilters`/`viewSorts`/`viewGroups` roots returned. The port required `viewId` on all
six, so the migration alone would have lost that capability; `upstream_view_children_id` now returns
`Option<Uuid>` (`handlers.rs:2104`) and `upstream_view_children` drops the `"viewId" = $2` predicate
through the existing `upstream_view_rows`/`ViewParam` path (`handlers.rs:2121`). The two db tests
that list fields present `viewId`, which is the reference-valid document, with every assertion kept;
the filters and sorts tests keep their unscoped documents, which is now the reference behaviour.
`ARG_SPECS` (`selection.rs:1200-1207`) already declared exactly this nullability, and
`missing_view_family_arguments_report_the_reference_contract` (`selection.rs:3207`) pins the
validator side.

`has_bearer_token` (`api.rs:689`) now reuses `auth::middleware::parse_bearer_scheme`, so the
suggestion strip is gated on the same case-insensitive, non-empty-token rule the request-side
extractor uses; a `bearer <token>` header keeps its hints and a `Basic` header loses them, as the
reference does.

**Closes two of the open tasks above.** Task 1: the `create|update|deleteFieldMetadata` aliases left
`is_metadata_root_field` (`api.rs:414`), so an alias is rejected by the root gate instead of falling
through to the handler default; nothing in `rust/crates` or the frontend sends them. Task 2: the gate
extracted to `unknown_root_rejection` (`api.rs:541`) and maps `OperationKind` to the schema type
name - `as_str()` is lowercase, the reference spells `Query`/`Mutation` - so a mutation document gets
`on type "Mutation"`, measured credential-less
on the reference, which answers `Cannot query field "createFieldMetadata" on type "Mutation".` with
GRAPHQL_VALIDATION_FAILED and no suggestion. Pinned by `the_field_metadata_aliases_are_not_metadata_roots`
(`api.rs:778`) and `the_root_gate_names_the_operation_type_the_reference_names` (`api.rs:792`). The
allow-list is 121 names (115 literals plus 6 `handlers::` constants) with no port-only root left in it.

**Credential probe recount on the final build (`74565e1`).** `auth-credential-probe.py` was re-run
against a lane build of the branch tip on `:3132` (same parity database and metadata redis as the
`:3131` capture above, a legacy HS256 ACCESS token re-minted from the derivation in
`auth/crypto.rs:124`) and shipped as `parity/backend/auth-port-probe-2026-12-01-final.json`.
`tools/credential-verdict.py` scores it against `auth-reference-probe-2026-12-01.json` on the same
basis the earlier verdict used and reproduces `65 / 80` for the `:3131` capture, so the two numbers
are comparable: the descriptor arm moves the count to **69 / 80**, and the only rows that change are
the four `POST /metadata … jwt_shaped_bearer` cases - no row regressed. The stricter mode of the same
tool, which compares each `userFriendlyMessage` text and parses REST bodies so JSON key order cannot
invent a diff, also scores 69 / 80; `auth-wording-diff.py` reports 53 because it compares the captured
body string literally. The 11 remaining rows are the ordering cases, not wording: five
`POST /metadata bogus_subfield` rows and one `… token` row (open task 4), four core-`/graphql`
metadata-root rows (open task 5) and two `POST /rest/people not-json` rows (open task 6).

The gate that caught nothing on the earlier runs flagged `clippy::redundant_closure` at
`auth/middleware.rs:134`, a line this lane introduced in `8800d61`; `1638142` passes the constructor
to `ok_or_else` directly. Final verdict on the branch tip: `FMT_EXIT=0`, `CLIPPY_EXIT=0`
(`cargo clippy -j 2 --workspace --all-targets -- -D warnings`), harness `HARNESS_EXIT=0` with
2077 passed / 0 failed from `bash tools/test-workspace.sh`.

**Registry additions this lane tabled (`316e433`).** `TYPE_REGISTRY` went 50 → 62 entries
(`selection.rs:33`): `ApiKeyForRole`, `ApplicationContentItem`, `AuthToken`, `FieldPermission`,
`FullName`, `ObjectPermission`, `PublicConnectionParametersOutput`, `RolePermissionFlag`,
`RowLevelPermissionPredicate`, `RowLevelPermissionPredicateGroup`, `RowLevelPermissionRule`,
`WorkspaceMember`, plus 126 child declarations of which 30 are
relation mappings merged into parents the permission tree reaches (`ApplicationContent` +20, `Role`
+11, `ApplicationTokenPair` +2, `PageLayoutTab` +1). The point is not the count: `validate_selection`
returns early for a type with no entry, so every nested selection under a served root was silently
permissive - `findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ bogusZzz } } }`
validated nothing. The test compares the port message against the reference string copied from the
live artifact, pinned by
`the_permission_tree_rejects_fields_the_reference_does_not_expose` (`selection.rs:3591`), and the
reference-valid tree in the same test stays clean.

**Probe premise corrected.** The earlier lane recorded that "reference introspection is disabled for
the credential state these probes run in". Introspection is disabled only for a credential-less
request (`NoSchemaIntrospectionCustomRule` behind
`useDisableIntrospectionAndSuggestionsForUnauthenticatedUsers`); an authenticated caller gets the full
universe - 730 types (378 OBJECT, 225 INPUT_OBJECT, 112 ENUM, 12 SCALAR, 3 UNION), 163 `Query` fields,
309 `Mutation` fields - which is how the registry rows above were derived. Evidence:
`parity/backend/auth-credential-contract-2026-12-01.json`,
`parity/backend/deep-selection-2026-12-01.json`, `parity/backend/view-root-args-2026-12-01.json`,
regenerated with `rust/tools/auth-credential-probe.py` and `rust/tools/probe-ref-validation.py`.

**New open tasks.**
9. `query/record_export.rs:825` parses the bearer header with `strip_prefix("Bearer ")` instead of
   `auth::middleware::parse_bearer_scheme`, so the subscription surface still disagrees with the
   extractor on scheme case.
10. Three reference types are UNIONs (`PageLayoutWidgetPosition`, `WidgetConfiguration`,
    `CommandMenuItemPayload`). They cannot be tabled in an object-typed `RegistryEntry`, so the
    differ's static union leg (`tools/api-surface-diff.py:1757-1785`, which reads only
    `TYPE_REGISTRY` and its `registryLines` index) reports all three as unvalidated even though
    `UNION_REGISTRY` (`metadata/api/selection.rs:2617`) is the table the validator actually reads.
    Measured 2026-12-03 against the live reference (`parity/backend/union-command-menu-payload-2026-12-03.json`,
    `parity/backend/reference-union-members-2026-12-03.json`): the two page-layout unions already
    answer the reference's messages, pinned by the tests at `metadata/api/selection.rs:15707` and
    `:15732`, so those two rows are instrument attribution and belong to the differ, not the port.
    `CommandMenuItemPayload` was a real gap — the name appeared nowhere in the port, so every
    selection under `commandMenuItems { payload … }` validated silently (6 of the 8 probe cases
    diverged). Now declared: the union and both members with their field lists in `UNION_REGISTRY`,
    the child tuple `("payload", "CommandMenuItemPayload")` on `CommandMenuItem`, and the
    `OBJECT_FIELD_TYPES` entry that carries the leaf rule's type text; pinned by
    `command_menu_item_payload_selections_are_validated_against_the_union_members`, which runs the
    8 cases through `findManyApplications { commandMenuItems { payload … } }` — the reference answers
    the same 8 messages on both paths (`parity/backend/union-command-menu-payload-2026-12-03.json`,
    `referenceNestedApplicationPath`).
    The top-level `commandMenuItems` root stays outside `ROOT_FIELDS`
    (`metadata/api/selection.rs:4001`, pinned `!is_validated_root` at `:12722`) because the port
    serves that root as a Relay connection (`metadata/api/handlers.rs:195`,
    `metadata/api/collections.rs:981`, tests `metadata/api/service.rs:5169-5633`) while the reference
    publishes an argument-less plain list — the `commandMenuItems` wire-contract cluster below.
    Table it only together with that cluster, otherwise the app's own query
    (`front-app/src/records.rs:62`, sent to `Endpoint::Metadata` at `:251-258`) starts failing
    validation on `edges`.
10b. `WidgetConfiguration` is declared in `UNION_REGISTRY` but the leaf rule does not reach it:
    `OBJECT_FIELD_TYPES` has no `("PageLayoutWidget", "configuration", "WidgetConfiguration!")` row,
    so a bare `configuration` answers `ok` where the reference answers
    `Field "configuration" of type "WidgetConfiguration!" must have a selection of subfields. Did you
    mean "configuration { ... }"?` (`metadata/api/selection.rs:11905`, the leaf rule; the port's own
    dashboard query sends the bare form at `front-app/src/dashboard.rs:53`, so it is rejected by the
    reference). Three pieces must land together: the `OBJECT_FIELD_TYPES` row, the client query in
    the reference's inline-fragment form, and the member-shaped answer at
    `metadata/api/service.rs:1692` (`page_layout_widget_dto`) plus the union-aware `project`
    (`service.rs:2168`), which today returns every selected member's fields.
11. The port's `/auth/impersonate*` routes have no reference counterpart, so their error wording has
    nothing to be measured against.
12. `metadata/api.rs:541` `unknown_root_rejection` never appends `Did you mean …?`, while the
    reference does once a workspace resolves: authenticated it answers
    `Cannot query field "views" on type "Query". Did you mean "field", "fields", or "getViews"?`
    (`parity/backend/deep-selection-2026-12-01.json`, `legacyViewRoots`), credential-less it matches
    the port exactly.
13. `User` cannot be tabled in `TYPE_REGISTRY` until the preference block moves (see the shape
    divergence below); it is the first bullet of open task 7 above and it is also what keeps the six
    `POST /metadata bogus_subfield …` probe rows open - `validate_selection` bails on the unregistered
    return type, so the port reaches the credential guard instead of answering the reference's
    `Cannot query field "bogusZzz" on type "User".` (Closed for `/metadata` on 2026-12-02 by the
    subsection below: the root was missing from `ROOT_FIELDS`, not only the type.)
14. The ten flat `User` preference/identity names the reference does not expose (`timeZone`,
    `dateFormat`, `timeFormat`, `numberFormat`, `colorScheme`, `uiScale`, `openRecordIn`,
    `calendarStartDay`, `name`, `avatarUrl`) are still admitted by the port and served by
    `current_user`, because `crates/front-app/src/auth.rs:461` and
    `crates/front-app/src/settings.rs:37` select them. They drop only with a front-end change that
    re-points both documents at `currentUser { workspaceMember { … } }`.
15. `TYPE_REGISTRY` stores field names without type text, so `validate_selection` cannot enforce the
    reference's nested leaf rule: `query{ currentUser { workspaceMember } }` and
    `query{ currentUser { currentUserWorkspace } }` answer `ok` here and
    `Field "X" of type "Y" must have a selection of subfields.` on the reference. Same for a selection
    under a scalar object field such as `WorkspaceMember.avatarUrl`.
16. Three `User` fields the port serves have no backing column: `userVars` (the reference answers `{}`),
    `isWorkspaceCreator` and `previousOnboardingStatus`. The null leaves are recorded in
    `parity/backend/user-preference-shape-2026-12-02-after.json`.

**`User` shape divergence, measured (`tools/ref-user-shape-probe.py`).** The reference answers a
credential-less `/metadata` document with schema validation before the credential guard, so field
existence is provable without a token; `parity/backend/user-preference-shape-2026-12-01.json` records
both sides for nineteen `currentUser` selections against a `:3132` build. Ten fields the port serves
are **not on the reference `User`**: `timeZone`, `dateFormat`, `timeFormat`, `numberFormat`,
`colorScheme`, `uiScale`, `openRecordIn`, `calendarStartDay`, `name`, `avatarUrl` each answer
`Cannot query field "X" on type "User".` (GRAPHQL_VALIDATION_FAILED), while `id`, `email`,
`firstName`, `lastName`, `locale`, `userVars` pass validation and reach the guard. The reference
carries the preferences on `currentUser { workspaceMember { … } }` - the same document validates and
resolves past the guard there - and `User` has 26 fields total. The port instead reads them off
`core."user"` (`handlers.rs:1904`) and emits them flat (`handlers.rs:1940`), and its
`currentUser.workspaceMember` resolves to `null`, so the reference path is not reachable at all: the
divergence starts below the GraphQL layer, in the table layout the settings-fixtures lane already
noted at `handlers.rs:1933-1934`. Two client documents depend on the flat shape:
`crates/front-app/src/auth.rs:461` and `crates/front-app/src/settings.rs:33`. Tabling `User` from the
reference introspection would reject both, so this is a data-model task for whoever owns the sign-in
surface, not a registry edit.

**`User` preference shape closed on the metadata surface (2026-12-02, `feature/user-preference-shape`).**
That last sentence is now superseded, and the reason is measurable. `tools/ref-user-shape-probe.py`
replays 24 `currentUser` documents against the reference (`:3001`, read-only, token re-minted with
`tools/mint-reference-token.py`) and against the port in four credential states (anonymous,
`Bearer garbage`, jwt-shaped, valid token), recording code/subCode/HTTP status, whether the body carried
a `data` key and every null leaf. Artifacts:
`parity/backend/user-preference-shape-2026-12-02-before.json` (the `:3000` build, pre-change) and
`parity/backend/user-preference-shape-2026-12-02-after.json` (this branch built in the worktree, served on
`NODE_PORT` 3055 against a private DB `nudge_upref` at 127.0.0.1:5444, seeded by
`tools/seed-parity-fixture.py`, token in `/tmp/nudge-token-upref.json`). Reference-vs-port state matches
went **108 / 156 → 124 / 156**, sixteen states closed, none regressed.

**Premise corrected.** Open task 13 recorded that table-ing `User` is what keeps the six
`POST /metadata bogus_subfield …` rows open. Table-ing the type is necessary but not sufficient:
`validate` only descends a selection for roots present in `ROOT_FIELDS` (`selection.rs:1224`), and
`currentUser` was never in that table, so `validate_selection` never ran for it and any subfield name
passed. `selection.rs:1240` adds `("currentUser", "User")`; the registry entry is then required or the
descent returns early again (`selection.rs:3006`). `TYPE_REGISTRY` went 69 → 77 entries
(`selection.rs:1077`): `User`, `AvailableWorkspaces`, `AvailableWorkspace`, `DeletedWorkspaceMember`,
`UserWorkspace`, `ObjectRecordsPermissions`, `RowLevelRecordsPermissions` and
`TwoFactorAuthenticationMethodSummary`, each field list copied from the captured introspection block.

**Wire shape.** `current_user` reports `__typename: "User"` (`handlers.rs:2031`; it reported
`"WorkspaceMember"`) and resolves the preference block from the real per-workspace row in
`current_workspace_member` (`handlers.rs:1935`, attached at `handlers.rs:2066`): the reference's sixteen
`WorkspaceMember` fields exactly. Live proof from the lane build: `calendarStartDay` is the member
column's number (`7`), `dateFormat`/`timeFormat`/`numberFormat` come back through `::text` because they
are per-workspace enum types, `avatarUrl` is `""` where the column is null (the reference answers `""`
for the same row), and `roles` resolve to `Admin` over `core.roleTarget` ⋈ `core.role` for the auth
context's `userWorkspaceId`. The flat names the port already served stay in the DTO and in the
registry, because `crates/front-app/src/auth.rs:461` and `crates/front-app/src/settings.rs:37` select
them; the after capture replays both documents and they still resolve (`status: ok`), which is the
regression guard for the client.

**Credential ordering.** `api.rs:202` authenticates before the parse, root-gate and selection gates
whenever a bearer is presented, and `credential_rejection` (`api.rs:332`) answers the guard's payload in
the shape the reference uses (`data: null` only for a missing token). A credential-less request keeps
validating first, so the port reproduces the reference's asymmetry. That closed the four
`parse_error`/`unknown_root` states where a garbage or jwt-shaped bearer used to reach validation
(`unknown_root` and `parse_error`, `GarbageBearer` + `JwtShapedBearer`).

**Probe recount.** `tools/auth-credential-probe.py` against the lane build
(`parity/backend/auth-port-probe-2026-12-02-upref.json`, 80 cases) scored with
`tools/credential-verdict.py` against the same stored reference leg as the `69 / 80` baseline moves to
**74 / 80 on both the verdict and the strict basis**. The five rows that close are
`POST /metadata bogus_subfield` in the `none`, `empty_bearer`, `no_scheme`, `basic` and `token` states;
no row newly diverges. The six that remain are outside this lane's scope: four core-`/graphql`
metadata-root rows (open task 5, `query/entry/graphql.rs`) and two `POST /rest/people not-json` rows
(open task 6, `query/entry/rest.rs`).

**Left open, measured.** Ten `User` names the reference rejects stay admitted by the port
(`timeZone`, `dateFormat`, `timeFormat`, `numberFormat`, `colorScheme`, `uiScale`, `openRecordIn`,
`calendarStartDay`, `name`, `avatarUrl`), which is the whole of the remaining `scalar:…` divergence in
the shape probe; closing it means re-pointing the two client documents at
`currentUser { workspaceMember { … } }`, which is front-end scope. Three served fields have no column to
read: `userVars` (the reference answers `{}`), `isWorkspaceCreator` and `previousOnboardingStatus`. The
nested "must have a selection of subfields" rule is not enforced under a tabled type —
`query{ currentUser { workspaceMember } }` and `query{ currentUser { currentUserWorkspace } }` stay `ok`
on the port while the reference rejects them — because `TYPE_REGISTRY` stores names without type text; it
needs per-field types, not another name list.

**CLOSED 2026-12-02 (main, `ab0676fa`).** Every item of the paragraph above is closed and measured —
the registry now carries the reference's 26 `User` fields (the 13 rejected names are gone), the two
client documents (`crates/front-app/src/auth.rs:461`, `crates/front-app/src/settings.rs:37`) read the
preference block from the nested `workspaceMember`, `userVars` / `previousOnboardingStatus` /
`isWorkspaceCreator` / `supportUserHash` answer the reference's values, the leaf rule is enforced for
every tabled type through the new `OBJECT_FIELD_TYPES` table, and the did-you-mean threshold matches
graphql-js. `tools/user-field-probe.py` scores **40 / 40** identical field verdicts against the live
reference; artifacts and derivation in `rust/parity/backend/user-type-parity-2026-12-02.md`.

**Pinned by.** `the_user_type_is_tabled_with_the_reference_preference_block`,
`user_selections_the_reference_accepts_stay_clean` and
`a_bogus_field_under_the_tabled_user_reports_the_reference_wording` (`selection.rs:5115`, `:5171`,
`:5199`) — the last compares the port message against the reference string copied from the artifact,
including `Cannot query field "deviceSessions" on type "User".`, which is what the
`tools/probe-ref-validation.py` `currentUser` "valid" case sends and the reference rejects.
`the_current_user_dto_carries_the_user_preferences` (`service.rs:6659`) now also reads the nested
document from a seeded workspace and compares `workspaceMember.id` against the row selected out of
`"{schema}"."workspaceMember"`, so the nested path cannot silently become a constant again.

**Gate.** `cargo fmt --check -p nudge-server` clean, clippy over the crate with `-D warnings` exit 0
(`cargo clippy -j 2 -p nudge-server --all-targets`), and
`cargo test -j 2 -p nudge-server --bins -- --test-threads=1` reports **1546 passed / 0 failed** against
`NUDGE_TEST_DATABASE_URL` on a lane database (`nudge_upref_test` at 127.0.0.1:5444) with
`TEST_REDIS_URL` / `TEST_METADATA_REDIS_URL` on redis 6389; the same suite at `aa4ef14d` counts 1543, the
three added tests being the registry/selection pair above and the extended current-user DTO test.

### Members/Roles leaf parity (feature/settings-members lane, 2026-12-01)

Scope: the `/settings/members` page — the three stateful Team/Invite/Roles tabs sharing the
`DevelopersHero`, and the `/settings/members/roles/:id` + approved-domain link targets. Everything
below is in `crates/front-app/src/settings.rs`, `crates/front-app/assets/settings-leaf.css`,
`tools/capture-settings-leaf.mjs`, `tools/diff-settings-leaf.mjs` and this file.

Measurement setup. Reference `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only, authed, dark).
The lane bundle is a release `sh tools/build-frontend.sh` of this worktree served by a second
`nudge-server` on `NODE_PORT` 3140 with `NUDGE_FRONTEND_DIST` pointed at
`crates/front-app/dist`, a private DB at 127.0.0.1:5455 (`nudge_sm_parity`) + redis 6391, token in
`/tmp/nudge-token-sm.json`. The reference renders in dark, so `capture-settings-leaf.mjs` gained
`LEAF_THEME` (seeds `localStorage['nudge.theme']`) and the port was recaptured `LEAF_THEME=dark`;
without it every colour compared light-vs-dark. Artifacts:
`parity/settings/leaf/{reference,nudge}-settings-members{,-invite,-roles}.{json,png}` and the
regenerated `leaf-diff.{md,json}`.

Structure (measured, all live in this session):
- `currentUser` is on `/metadata`; the member rows are `workspaceMembers` on `/graphql`
  (`Endpoint::Core`) — `WORKSPACE_MEMBERS_QUERY` (`settings.rs:35`) selects
  `id name{firstName lastName} userEmail avatarUrl position`; the `name` composite is why
  `member_display_name` joins trimmed parts. Roles come from `query GetRoles` on `/metadata`
  (`ROLES_QUERY`, `settings.rs:36`).
- The tab strip is one URL with client state; initial tab is Team (`settings.rs:280`, reset at
  `:332`), so a plain `/settings/members` capture pairs with the reference `settings-members` slug.

Node pairs (reference vs port, matched on `kind::text::href::inputType`, 2026-12-01, dark):

| tab    | ref leaves | port leaves | paired | style/geometry deltas |
|--------|-----------:|------------:|-------:|----------------------:|
| Team   |         15 |          10 |      9 |                     2 |
| Invite |         16 |          16 |     16 |                     6 |
| Roles  |         17 |          16 |     12 |                     5 |

Closed this session: the dual search pill (reference Team input is bare in a wrapper pill,
radius 0; reference Roles input is itself the pill, radius 16 / padding-left 28 for the overlay
icon — `settings-leaf.css:968` base, `.members-search-roles` `:997`), the flat App cell (reference
"Custom" is plain text 11.96px = `--t-font-size-sm`, transparent, no pill — `.roles-app-chip`), the
single-line invite email row + full-width flat approved-domain row (`.members-invite-email-row`
`nowrap`, `.invite-domain-add` bg `--t-background-secondary` 0.106 / padding 8 / no radius), and the
`settings-tab-content-members { padding-top: 0 }` (`:337`) that removed the uniform +24 vertical
offset across all three tabs. Invite deltas went 9 → 6 from these. Both search inputs are now
delta-free.

Wire-derived gaps, left unfaked and recorded as open server tasks:
- Invite link input renders empty (`settings.rs:2337`, `value=""`) because `currentWorkspace`
  exposes no `inviteHash` to the client. The column exists
  (`crates/server/src/metadata/api/service.rs:2496`) but `ClientConfig`
  (`crates/front-core/src/client_config.rs:9-37`) has no field for it and no surfaced query returns
  it. Server task: surface `inviteHash` so the input reads `{serverUrl}/invite/{hash}`.
- The App chip is the hardcoded string "Custom" (`settings.rs:2307`) because `getRoles` selects
  `applicationId` (`ROLES_QUERY`, `settings.rs:36`) but no resolvable application **name** —
  the literal is the seeded workspace custom application name
  (`crates/server/src/auth/service.rs:162`). Server task: expose application name from `applicationId`.
- The Assigned-to cells are empty (`settings.rs:2309`) because `role.workspaceMembers` is an array
  of `userWorkspaceId`s (`crates/server/src/metadata/api/roles.rs:391`) that do not match the Core
  `workspaceMember.id` used by `WORKSPACE_MEMBERS_QUERY`; there is no join key, so the avatar strip
  renders blank.
- Existing approved-access domains are not listed in the Invite tab. The entity is registered
  (`crates/server/src/metadata/builders.rs:52` `approvedAccessDomains`) but the page only renders the
  "Add" link (`settings.rs:2378`); a list query is a client-wiring follow-up.
- The per-row role dropdown and any set-default/assign mutation are not wired: `roles.rs` has no
  `defaultRole`/`assignRole`/`updateRoleForUsers` op (grep empty).

Residuals (visual, not server-blocked):
- `t-button` carries `gap: 4px`; the reference filter/Open/Copy/Invite buttons compute `gap: normal`.
  That lives in the shared `t-button` primitive (front-ui), outside this lane's owned files.
- The App cell sits at `left 340` vs reference `360` (20px): the reference precedes the app name with
  a small application-logo glyph; the port has text only (the same `applicationId`→name gap above).
- Team/Roles "missing" role links, member names and `P`/`-` initials are own-5455 fixture divergence
  (reference workspace has a `Parity Probe` member and different role UUIDs); data, not structure.
## Live workspace-switcher menu measurement (2026-12-01, workspace-switcher lane)

Origins: reference `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, port
`http://127.0.0.1:3119` (lane bundle served through `NUDGE_FRONTEND_DIST`), both 1440x900,
theme System, route `/objects/people`. Evidence:
`parity/drawer/workspace-switcher-reference.json`,
`parity/drawer/workspace-switcher-nudge-before.json` and
`parity/drawer/workspace-switcher-nudge-after.json`, each with `-open`/`-closed` screenshots,
plus `parity/drawer/workspace-switcher-diff-before-after.json` (50 entries) and
`parity/drawer/workspace-switcher-diff-after.json` (12 entries). Each capture now carries a
`pages` block with the Themes, Open-records-in and More states, written by
`tools/capture-workspace-switcher.mjs` under `CAPTURE_PAGES=1`; the item sweep is scoped to the
popover root, so a closed port menu no longer contributes the shell's View-type menu items.

Database state for these runs: the parity Postgres on `127.0.0.1:5444` was rebuilt earlier on
2026-12-01, so the port side runs against workspace `225e7928-607e-438c-b6c2-950a7b675206`
(read from the token claim, never hardcoded) with the seeded fixture row present - the
after screenshots show `Bob Diaz` and `All People . 1`, and neither capture contains a pool
timeout or a 500. The committed before baseline predates that rebuild and carries the older
workspace (`Nudge workspace`), which is one of the two reasons its diff entry count is not
comparable node-for-node.

### Reference behaviour

The chip is a `div[role=button][tabindex=0][aria-haspopup=menu]` wrapper (154x28 at 8,9.5)
around a 149.33x28 pill (radius 16, padding 3, gap 8, font-weight 500). One click opens a
single portal at (13,6.5) 200x143, `[role=menu]`, radius 16, one border, box-shadow
`2px 4px 16px` + `0 2px 4px`: header 198x33 (avatar, workspace name, 24x24 More button at
180,12), then three 190x32 rows at x=18, y=44.5/78.5/112.5, radius 12, `role=menuitem`, roving
tabindex 0/-1/-1 - `Theme . System`, `Open in . Side panel`, `Invite user`. The Invite row is an
anchor to `/settings/members#invite` with `data-discover="true"`.

| state | reference | port before | port after |
| --- | --- | --- | --- |
| chip click | opens the menu | dead button, no popover of its own | opens the menu |
| popup | (13,6.5) 200x143 | extractor fell back to the View-type menu: (0,0,0,0), 30 items | (13,6.5) 200x143, 3 items |
| rows | as above | - | same text, rects, radius, tabindex |
| Themes page | same popup 200x143, no header, full-bleed back row 198x33, System/Dark/Light 190x32 with `aria-pressed`, `data-indicator="check"`, `data-selected` on the current choice, current choice focused | - | popup 200x143, back row 198x33, choices with the same attributes, focus `System` |
| Open-records page | same popup 200x109, back row `Open records in`, Side panel/Full page | - | 200x109, focus `Side panel` |
| More | second `[role=menu]` portal at (180,35.5) 200x42, `data-instant="click"`, More button flips `aria-expanded="true"`, focus `Log out` | - | in-surface panel at (18,45.5) 190x50, focus `Log out` |
| Escape | closes, focus returns to the chip (`isChip: true`) | - | closes, focus on `.t-popover-trigger` |
| outside click | closes | - | closes |
| ArrowDown from open | focus `Open in . Side panel` | - | focus `Open in . Side panel` |
| choosing a theme | `persistedColorSchemeState="System"`, zero new requests, no navigation | - | `nudge.theme=system`, `newRequests: []`, no navigation |

The 50-entry before/after file is qualitative, not a node count: the before capture predates
the scoped extractor, so its recorded "popover" is the pre-existing View-type menu and its chip
text is the older fixture workspace (`NNudge workspace` against `MMy Workspace`).

### Remaining reference/after diffs (12)

All sit at the `front-ui` Popover layer rather than in the menu markup:
`chip.attr.aria-haspopup` `menu` vs `dialog`; `chip.attr.role` `button` vs absent;
`chip.attr.tabindex` `0` vs absent; `chip.style.display` `block` vs `flex`, with `alignItems`,
`minWidth` and `cursor` following from that; `chip.style.width`/`chip.rect.w` 154 vs 149.33 -
the port's trigger is the pill's parent with zero padding, so the wrapper level collapses;
`popover.role` `menu` vs `dialog`; `popover.style.position` `static` vs `fixed`;
`popover.style.zIndex` `auto` vs `2147483647`.

### Open tasks

1. Multi-workspace list and switching. `crates/front-app/src/layout.rs:522` gates the
   `Create Workspace` row on `access.config.is_multi_workspace_enabled`, which
   `crates/front-core/src/client_config.rs:59` hardcodes to `false` and
   `crates/front-core/src/client_config.rs:141` asserts. There is no workspace-list query in
   the port (`crates/front-app/src/auth.rs:461` selects `currentUserWorkspace { id ... }` only)
   and no `switchWorkspace`/`switch_workspace` symbol anywhere in `crates/server/src`, so the
   list-plus-switch state cannot be rendered until a server operation exists. Locally the
   reference is in the same single-workspace state and shows no workspace list, which is what
   the port now reproduces.
2. Menu choices are not persisted to the member record.
   `crates/server/src/metadata/api/roles.rs:1503` whitelists `locale`, `defaultAvatarUrl` and
   `inboxNotificationLevel` for the update path; upstream writes `colorScheme` from
   `packages/twenty-front/src/modules/workspace-member/hooks/useColorScheme.ts:31` and
   `openRecordIn` from
   `packages/twenty-front/src/modules/settings/experience/hooks/useOpenRecordInPreference.ts:10`.
   The port's Theme and Open-in rows therefore reach `localStorage` only.
3. `openRecordIn` is absent from the shell query (`crates/front-app/src/auth.rs:461`) and is
   read through `setting_text(user, "openRecordIn")` at
   `crates/front-app/src/settings.rs:1715`, so the menu and the Experience leaf share one local
   value with no server round-trip.
4. Boot theme fallback. `crates/front-app/src/app.rs:177` seeds the theme signal from
   `read_storage("nudge.theme")` only, so a member who picks Dark in the menu elsewhere boots
   into System here.
5. More panel delivery. It renders in-surface (`.workspace-menu-nested`,
   `crates/front-app/assets/drawer-tabs.css:441`, absolutely positioned inside the popover)
   while the reference opens a second portal at (180,35.5) 200x42; the flyout needs
   nested-popover/portal support in `crates/front-ui/src/components/popover.rs`.
6. Trigger attributes. `crates/front-ui/src/components/popover.rs:526` emits
   `aria-haspopup="dialog"` and offers no `role`/`tabindex` passthrough, and
   `crates/front-ui/src/components/popover.rs:561` asserts that exact string, so closing the
   chip diffs means editing front-ui plus its test - outside this lane's write scope.
7. Popup role. `crates/front-ui/src/components/popover.rs:489` renders `role="dialog"` where
   the reference popup is `role="menu"`.
8. Popup positioning. The inline `position: fixed` set by the popover positioning code plus
   `crates/front-app/assets/primitives.css:127-128` (`position: absolute`,
   `z-index: var(--t-last-layer-z-index)`) produce `fixed`/`2147483647` against the reference's
   `static`/`auto` inside its own positioner.
9. Submenu DOM retention. The reference keeps the root rows mounted but hidden while a page is
   open (their rects read 0,0,0,0 in the `pages` block), so a page-level sweep counts 3 items;
   the port unmounts them and counts 0. The port additionally keeps three closed
   `[role=menu]` popover roots at (0,0,0,0) from the shell chrome, which the reference does not
   expose.
10. Invite row. It is an anchor with `prevent_default()` plus the router action, matching the
    reference's `data-discover` anchor, but the port has no client-router prefetch behind it, so
    the destination loads on click rather than from a warmed cache.

Gate on this lane's tree: `cargo fmt --all` clean, `cargo test -j 2 -p nudge-front-app`
263 passed / 0 failed with no warnings, `cargo clippy -j 2 -p nudge-front-app --all-targets`
with no warnings.
## Live dashboards-plane measurement (2026-12-01, dashboards-plane lane)

Evidence in `parity/dashboards/`: reference
`dashboards-reference-records-2026-12-01.json` (`/objects/dashboards`, 295 nodes,
authenticated session) and `dashboards-reference-dashboards-route-2026-12-01.json`
(`/dashboards`, the reference's own 404). Port before:
`dashboards-nudge-show-before.json`, `dashboards-nudge-records-before.json`,
`dashboards-nudge-dashboards-route-before.json`. Port after:
`dashboards-nudge-show-light-after.json` (light, 1440x900) and
`dashboards-nudge-show-after.json` (same route, dark),
`dashboards-nudge-empty-light-after.json` (first-widget placeholder, full shell) and
`dashboards-nudge-empty-grid-after.json` (same placeholder, `.react-grid-item` root),
`dashboards-nudge-css-rules-light-after.json` (rules matched by `.page-layout-grid`),
and `port-layout-2026-12-01.json` (the wire payload the parser test reads).
`dashboards-reference-list-2026-12-01.json` is a pre-auth `/welcome` redirect and is
not evidence. Capture: `tools/capture-dashboards.mjs` with `PARITY_MODE`,
`PARITY_THEME`, `PARITY_ROOT`, `PARITY_SUFFIX`, `PARITY_ROUTES`, `PARITY_CSS_TARGET`
(a JS expression, not a selector).

Route truth was measured, not assumed. `/dashboards` is not a route in 2.61.0 - the
reference serves its 404 there ("The page you're seeking is either gone or never was.
Let's get you back on track"); the list lives at `/objects/dashboards` ("All
Dashboards · 0", columns Title / Created by / Creation date / Last update, empty state
"Add your first Dashboard" / "Use our API or add your first Dashboard manually" / "Add
a Dashboard"); the detail is `/object/dashboard/:id`. The port fires the operations
the reference list fired (`FindManyDashboards`, `AggregateDashboards`) plus
`FindOnePageLayout` on the detail page.

Measurement boundary: the live reference workspace holds zero DASHBOARD page layouts and
its database is read-only, so no reference widget grid could be screenshotted.
Everything structural is therefore taken from Twenty 2.61.0 source
(`PageLayoutGridLayout.tsx:60-88`, `constants/PageLayoutGridMargin.ts`,
`constants/PageLayoutGridRowHeight.ts`, `constants/PageLayoutGridItemZIndex.ts`,
`WidgetCard.tsx:38-112`, `WidgetCardHeader.tsx`, `useWidgetRendererState.ts:50-66`,
`NoDataLayer.tsx:22-32`, `PageLayoutWidgetNoDataDisplay.tsx:8-14`,
`DashboardWidgetPlaceholder.tsx`) and then confirmed against the port's own wire
capture and live pixels.

Built: `crates/front-app/src/dashboard.rs` (route page, layout parser, grid, card
shells, per-type content, placeholder, 12 tests) and
`crates/front-app/assets/dashboard.css`, with one route line at
`crates/front-app/src/app.rs:299`. The grid is CSS grid driven by `--widget-*` custom
properties (`dashboard.rs:63`) rather than react-grid-layout: 12 columns of `minmax(0,
1fr)`, `grid-auto-rows: 55px`, 8px gaps.

Node diff on `/object/dashboard/21e5571b-36e2-431f-99f1-8d0ab3fedb4f` (8 widgets in the
lane database: 6 GRAPH, 1 IFRAME, 1 STANDALONE_RICH_TEXT): 176 → 241 nodes. Grid
containers 0 → 1, `.react-grid-item` 0 → 8, cards 0 → 8, headers 0 → 7 (the rich-text
card is header-less), chart surfaces 0 → 6, iframe 0 → 1, rich-text document 0 → 1, titles
0 → 7.

Measured on the port, light, 1440x900:

- `.page-layout-grid`: `grid-template-columns` 12 x 87.6562px, `grid-auto-rows` 55px,
  row/column gap 8px, padding 8px, `box-sizing: border-box`, `user-select: none`,
  `position: relative` (`PageLayoutGridLayout.tsx:60-67`; margin 8, rowHeight 55 and
  z-index 2 come from the constants above).
- `.react-grid-item`: 566.0 x 370.0, which is 6 columns (6 x 87.6562 + 5 x 8) by 6 rows
  (6 x 55 + 5 x 8); `z-index: 2`, `user-select: auto`
  (`PageLayoutGridLayout.tsx:76-78`).
- framed card: radius 16px, `border-top: 1px solid color(display-p3 0.945 0.945 0.945)`
  (= `border.color.light`), background `color(display-p3 0.988 0.988 0.988)` (=
  `background.secondary`), `padding: 8px`, `cursor: auto` in view mode. The
  header-less rich-text card measures `padding: 0px`, the `headerLess !== true` branch
  of `WidgetCard.tsx:91-94`.
- the 16px radius is not the 8px of `border.radius.md`: `--t-border-radius-md` is
  re-declared inside `@supports (corner-shape: squircle)` at `tokens-light.css:1027`,
  mirroring `twenty-ui/src/theme/theme-light.css:1046`. Both sides resolve the same
  token, so this is parity, not drift.
- card header: 24px tall (`spacing[6]`), `flex-shrink: 0`, `box-sizing: border-box`;
  title 13px, weight 500, `font.color.primary`.
- header-less types: `dashboard.rs:32-41` lists STANDALONE_RICH_TEXT, EMAIL_THREAD,
  MESSAGE_CAMPAIGN_BODY, MESSAGE_CAMPAIGN_DETAILS, WORKFLOW, WORKFLOW_VERSION,
  WORKFLOW_RUN and CHAT - set-equal to `useWidgetRendererState.ts:50-57`, hidden only
  in view mode, which is all the port renders.
- configured graph with no rows: `<text class="graph-widget-no-data">No data</text>` at
  13px (`font.size.md`) filled with `--t-font-color-tertiary`, per
  `NoDataLayer.tsx:26-31`.
- the incomplete-config pill (No Data / Invalid URL, `dashboard.rs:43-46`) is
  unreachable on this fixture because every graph carries a configuration and the
  iframe a live URL; `dashboard.rs:798` and `:863` cover both labels and `:887`
  asserts the tooltip copy only enters the DOM once the popup is open, which is also
  how the reference behaves (`PageLayoutWidgetStatusDisplay.tsx:26-37` renders the
  status inside the `Tooltip` portal).
- first-widget placeholder (empty layout seeded in the lane database): item 379.7 x 244
  = 4 columns x 4 rows, the `{x: 0, y: 0, w: 4, h: 4}` desktop geometry of
  `DashboardWidgetPlaceholder.tsx`; card radius 16px, `cursor: pointer`; header slot
  24px reading "Add Widget"; animated art 160 x 105.5 with a 130 x 82.4 moving layer;
  copy "Add widget" at 16px/600 and "Click to add your first widget" at 12px,
  line-height 17.94px, `font.color.tertiary`. Both themes were captured and all four
  PNG paths return HTTP 200 from the bundle.

Deviation from the lane's write scope, additive only and touching no other lane's file:
four reference placeholder PNGs copied to
`crates/front-app/assets/images/placeholders/`
(`{background,dark-background}/no_widgets_bg.png`,
`{moving-image,dark-moving-image}/no_widgets.png`), the `mod dashboard` line at
`crates/front-app/src/main.rs:13`, and the stylesheet link at
`crates/front-app/index.html:98`. `record_empty_state.rs` was not modified:
`PlaceholderType` has no `NoWidgets` variant (`record_empty_state.rs:25-41`), so
`dashboard.rs:612` builds the placeholder against the shared `.record-grid-empty*`
classes in `empty-states.css` instead of the private
`AnimatedPlaceholder`/`bind_placeholder_parallax` pair
(`record_empty_state.rs:219-241`, `:266`).

Environment churn: the local parity Postgres on 127.0.0.1:5444 was rebuilt after the `-after`
captures above (which ran against a private clone on 5447, now retired - they stay as the original
evidence), so every capture step was re-run against the canonical database with a workspace signed
up at runtime and no workspace id hardcoded anywhere in the lane. The dashboard fixture is now
reproducible: `tools/seed-dashboards-fixture.py <database>` recreates the captured page layout (tab
plus the eight widgets read from `port-layout-2026-12-01.json`) and the empty layout, links both to
dashboard rows in the workspace schema because `createDashboard` provisions no layout (open task 3
below), and resolves graph `objectMetadataId` from the target database's `opportunities` object
instead of copying ids. The canonical person fixture (Bob Diaz) was inserted alongside; this surface
renders no person rows, so it does not move any number below.

Reproduction on that rebuilt environment: `dashboards-nudge-rebuild-summary-2026-12-01.json` compares
the fresh captures with the originals - show 241 vs 241 nodes (8 grid items, 8 cards, 7 headers,
6 chart surfaces, 1 iframe) and empty 163 vs 163 nodes (1 placeholder, 7 empty-state nodes), titles
in the same order, `styleDiff` empty on both routes, screenshots
`dashboards-nudge-show-rebuild.png` and `dashboards-nudge-empty-rebuild.png`.

Gate: `cargo fmt --all` clean, `cargo test -j 2 -p nudge-front-app` 268/0 with 0
warnings, `cargo clippy -j 2 -p nudge-front-app --all-targets` clean, `trunk build`
re-hashed to `dashboard-808363ca56a000ae.css` with the new rules confirmed in `dist/`.

Open tasks (outside this lane's files, each with the reference behaviour it must reach):

1. No chart-data transport. The reference resolves widget data server-side
   (`twenty-server/src/modules/dashboard/chart-data/services/{bar,pie,line}-chart-data.service.ts`)
   from `query BarChartData($input: BarChartDataInput!)`
   (`page-layout/widgets/graph/graphql/queries/barChartData.ts:3-6`); the port has
   zero hits for `barChartData`, so every graph renders the `No data` layer. Landing
   point: a dispatch arm beside
   `crates/server/src/metadata/api/page_layouts.rs:95-106`.
2. No way to add a widget. `page_layouts.rs:93-107` exposes queries plus update only -
   nothing creates or deletes a tab or widget - and
   `update_page_layout_with_tabs_and_widgets` (`:604`) requires every widget to
   already exist: `require_uuid(widget_object.get("id"), "tabs[].widgets[].id")` at
   `:707-710`, `fetch_widget(...).ok_or_else(widget_not_found)` at `:711-712`.
3. `createDashboard` provisions no layout. Measured live on the port: the mutation
   returns `pageLayoutId: null`, so a dashboard created through the product cannot
   reach the empty state captured above (the capture needed a seeded `core.pageLayout`
   + `core.pageLayoutTab`). The reference seeds its default dashboard with a
   STANDALONE_RICH_TEXT welcome widget
   (`page-layout/utils/createDefaultStandaloneRichTextWidget.ts:33-35`). Landing
   point: a side effect in `crates/server/src/query/runner/create.rs:366`; the
   mutation is advertised from `crates/server/src/query/entry/graphql.rs:4069-4073`
   and `crates/server/src/metadata/api/schema.rs:414`.
4. Wrong drawer target. `crates/front-app/src/command_menu.rs:262` maps
   `GO_TO_DASHBOARDS` to `/dashboards`, which the reference serves as a 404; the
   surface is `/objects/dashboards`.
5. 404 copy differs. `crates/front-app/src/pages.rs:736-740` renders "Page not found" /
   "Return to workspace"; on the same path the reference renders "The page you're
   seeking is either gone or never was. Let's get you back on track" / "Back to
   content".
6. `PlaceholderType` (`crates/front-app/src/record_empty_state.rs:25-41`) has no
   `NoWidgets` slug, so the dashboard placeholder duplicates two `<img>` elements
   instead of reusing `AnimatedPlaceholder` (`:219-241`) and its parallax binder
   (`:266`); the url helpers at `:205`/`:212` already take a slug.
7. Edit-mode surface not ported (widget picker, drag, resize, tab bar, remove), pending
   tasks 2 and 3 and an `isEditable` path into the card; the hover and border rules it
   must reach are recorded above from `WidgetCard.tsx:100-112`.

## Page-layout surface close-out (2026-12-01, dashboards-data lane)

Reference contract was measured before the code changed: the metadata SDL was
introspected and 13 validation strings plus the DTO field lists were captured
read-only against `127.0.0.1:3001` (token re-minted through
`crates/../rust/tools/mint-reference-token.py`, never printed). Two artifacts hold
the evidence: `parity/dashboards/reference-pagelayout-schema-2026-12-01.json`
(roots, input types, enums) and
`parity/dashboards/reference-pagelayout-validation-2026-12-01.json` (the exact
messages the port must answer). `parity/dashboards/reference-dashboard-layouts-2026-12-01.json`
is the third capture; it records that the reference workspace holds **zero**
DASHBOARD layouts and zero dashboards (`getPageLayouts(pageLayoutType: DASHBOARD)`
-> `[]`, `dashboards` -> `totalCount: 0`), so the provisioning strings below come
from the upstream source rather than a live row, and it pins the reference DTO
field lists used by the deviation notes.

Open tasks 2 and 3 from the previous section are now carried by code:

- Six write roots reach the metadata API: `createPageLayout`,
  `createPageLayoutTab`, `createPageLayoutWidget`, `destroyPageLayout`,
  `destroyPageLayoutTab`, `destroyPageLayoutWidget`
  (`crates/server/src/metadata/api.rs:491-500`,
  `crates/server/src/metadata/api/handlers.rs:206-211`, handlers at
  `crates/server/src/metadata/api/page_layouts.rs:518`, `:575`, `:636`, `:715`,
  `:741`, `:767`). Each returns the reference node shape and publishes the
  Created/Deleted metadata events; the destroys answer `true`.
  `assert_layouts_write` (`page_layouts.rs:309`) gates them on the LAYOUTS
  permission flag.
- The reference validation contract is registered, not approximated:
  `PAGE_LAYOUT_TYPES` / `LAYOUT_MODES` / `WIDGET_TYPES` (26 values) /
  `WIDGET_CONFIGURATION_TYPES` (30 values) at `page_layouts.rs:56`, `:64`, `:66`,
  `:95`, with `unsupported_widget_configuration_type` (`:127`) and
  `validate_widget_configuration` (`:251`) reproducing the measured messages.
  `grid_position_of` (`:277`) applies the upstream
  `DEFAULT_LEGACY_GRID_POSITION` (`{row:0,column:0,rowSpan:1,columnSpan:12}`)
  unless the tab is in GRID mode.
- Root/input/enum registration for the six creates, six destroys and the four
  `updatePageLayout*` roots: `selection.rs:1044-1050` (ROOT_FIELDS), `:1120-1129`
  (ROOT_TYPE_TEXTS), `:1215-1288` (ARG_SPECS), `:1757`+ (INPUT_TYPES, including
  `UpdatePageLayoutWithTabsInput`, `UpdatePageLayoutTabWithWidgetsInput`,
  `UpdatePageLayoutWidgetWithIdInput`), `PageLayoutTabLayoutMode` and `WidgetType`
  in ENUM_VALUES. The four update roots were previously unregistered, which made
  the required-argument assertion observe `[]`.
- `createDashboard` now provisions its layout the way the upstream create hook
  does: `crates/server/src/query/runner/create.rs:136` calls
  `provision_dashboard_page_layouts` (`:288`), which skips a record that already
  carries `pageLayoutId`, resolves the owning application from
  `core.workspace."workspaceCustomApplicationId"`, inserts
  `'Dashboard Layout'`/`DASHBOARD`/`objectMetadataId NULL`/`isFirstTabPinned true`
  plus one `'Tab 1'`/`position 0`/`GRID`/`isActive true` tab, and writes the id
  back into the record before the row insert. Upstream reference:
  `modules/dashboard/services/dashboard-to-page-layout-sync.service.ts:28-48`,
  `dashboard-create-one.pre-query.hook.ts:30-41`,
  `from-create-page-layout-input-to-flat-page-layout-to-create.util.ts` (`isFirstTabPinned: true`,
  `applicationId = workspaceCustomFlatApplication`),
  `from-create-page-layout-tab-input-to-flat-page-layout-tab-to-create.util.ts`
  (`position ?? 0`, `isActive: true`, `icon: null`, `layoutMode ?? GRID`).

Open tasks 4 and 5 are carried by the frontend:
`crates/front-app/src/command_menu.rs:262-264` resolves `GO_TO_DASHBOARDS` from object
metadata (`objects.iter().find(|o| o.name_singular == "dashboard")` ->
`object_route` -> `/objects/dashboards`; the item drops out when the object is
absent) instead of hardcoding `/dashboards`, and `NotFoundPage` in
`crates/front-app/src/pages.rs:740` renders the reference copy
("Off the beaten path" / "The page you're seeking is either gone or never was.
Let's get you back on track" / "Back to content") with
`PageTitle "Page Not Found | Nudge"`.
`crates/front-app/src/command_menu.rs:1428` pins the resolved route in a test.

Tests added (all run against a lane-private Postgres, no assertion weakened):

- `metadata::api::selection::tests::page_layout_create_and_destroy_roots_match_the_reference_contract`
  - the captured messages verbatim, 10 valid literal documents, one variable
    document (log `parity/dashboards/test-selection.log`: 1 passed / 0 failed).
- `metadata::api::collections::reference_root_tests::page_layout_create_operations_return_the_reference_nodes`,
  `..._destroy_operations_hard_delete_and_answer_true`,
  `..._create_operations_answer_the_reference_error_codes`
  (log `parity/dashboards/test-pagelayout-db.log`: 3 passed / 0 failed; they cover
  whitespace collapse `"  My   Dashboard  "` -> `"My Dashboard"`, the stored
  `"gridPosition"` JSON round-trip, cascade counts and the BAD_USER_INPUT /
  NOT_FOUND codes).
- `query::runner::create::db_tests::creating_a_dashboard_provisions_the_upstream_layout_and_tab`
  (log `parity/dashboards/test-create-dashboard.log`: 1 passed / 0 failed; asserts
  the layout and tab columns, that an explicit `pageLayoutId` provisions nothing,
  that a person create provisions nothing, and that a two-record batch gets two
  distinct layouts).

Deliberate deviations, each still open:

1. Three reference metadata roots are not ported: `resetPageLayoutToDefault`,
   `resetPageLayoutTabToDefault`, `resetPageLayoutWidgetToDefault` (measured list
   in `parity/dashboards/reference-dashboard-layouts-2026-12-01.json`,
   `root_naming.metadata_page_layout_mutations`).
2. Dashboard destroy does not cascade to its layout, so a destroyed dashboard
   leaves an orphan `core.pageLayout`. Upstream:
   `dashboard-destroy-{one,many}.pre-query.hook.ts:29` ->
   `destroyPageLayoutsForDashboards` -> `pageLayoutService.destroyMany`
   (`dashboard-to-page-layout-sync.service.ts:50-81`). Landing point: the destroy
   arm of `crates/server/src/query/runner/mutation.rs:47`
   (`FilteredMutationKind::Destroy`, executed by `run_mutation_one` at `:731`).
3. `updateLinkedDashboardsUpdatedAtBy{Tab,Widget}Id` side effects are unported -
   touching a tab or widget does not bump the linked dashboards' `updatedAt`.
4. Per-widget-type configuration validation is only shape-level here
   (`page_layouts.rs:251`); the reference runs class-validator DTOs per type
   (`validate-widget-configuration-input.util.ts:52-259`).
5. `PageLayoutWidgetPosition` and `WidgetConfiguration` are registered as empty
   union types (`selection.rs:694`), so a subfield selection cannot resolve even
   though the reference exposes three position members with their scalar fields
   (measured in the same artifact, `unions.PageLayoutWidgetPosition.possibleTypes`).
6. The port's widget DTO still carries `gridPosition`
   (`crates/server/src/metadata/api/service.rs:1679`); the reference
   `PageLayoutWidget` has 18 fields and `gridPosition` is not one of them
   (measured `unions.WidgetDto.fields` list).
7. `LAYOUT_MODES` (`page_layouts.rs:64`) accepts `CANVAS` beyond the reference
   `PageLayoutTabLayoutMode` values, which the capture lists as GRID and
   VERTICAL_LIST plus the canvas member of the position union.
8. `crates/front-app/assets/style.css:499` (`.stub-page p, .not-found a`) leaves the
   new `<p>` in `NotFoundPage` unstyled; that file belongs to the dm-mono-font
   lane, so the colour rule was not touched here.
9. Items 1, 6 and 7 of the previous section (chart-data transport,
   `PlaceholderType` NoWidgets slug, edit-mode surface) remain open and were not
   in this lane's scope.
10. The 404 is copy-level parity only. The reference renders a fixed backdrop
    overlay (`NotFound.tsx:21-34` `StyledBackDrop` with
    `z-index: RootStackingContextZIndices.NotFound`, `backdrop-filter`,
    `background.transparent.secondary`), an `ErrorState.Root` around
    `AnimatedPlaceholder type="error404"` (`:46-48`) and a `BackgroundMockPage`
    behind it (`:69-71`), and the button is a `MainButton` inside a 200 px
    container (`:36-38`, `:60-66`). The port renders a plain `.not-found` grid
    (`crates/front-app/src/pages.rs:736-745`). Same wording, different DOM.

## Live motion-token residual close-out (2026-12-01, animation-residuals lane)

Closes the open items the animation-tokens section listed. Same reference and same token
values (`fast .15 / normal .3 / instant .075`); the reference side of each row is taken from
`parity/ui/animations-reference-2026-12-01.json`, the port-before from
`parity/ui/animations-port-3000-2026-12-01.json`, and the port-after from a fresh capture of
this branch's bundle (`parity/ui/anim-residuals-port3-2026-12-01.json`, second server on
`:3010` via `NUDGE_FRONTEND_DIST`, debug `target/debug/nudge-server`, parity DB, `--settle 30000`
so the cold debug wasm booted before the first scan).

| residual | file:line | port before | port after | reference (live) | status |
| --- | --- | --- | --- | --- | --- |
| cell background transition | `parity-cells.css:110` (`.record-table-row span.record-table-cell`) | no cell transition | `background-color 0.12s ease-out` | `.seaqonp { background-color 0.12s ease-out }` (`animations.css:360`), 40 el | closed (measured on people/row-hover/side-panel/command-menu) |
| drawer header button | `drawer-tabs.css:179` (`.drawer-header-button`) | `background 0.15s ease` | `background 0.1s ease` | header-button probe `background 0.1s ease` (`Button.module.scss:47`) | closed |
| drawer section action | `drawer-tabs.css:240` (`.drawer-section-action`) | `background 0.15s ease` | `background 0.1s ease` | same Button probe | closed |
| drawer tab label | `drawer-tabs.css:79` (`.drawer-tab-label`) | `width 0.3s ease-in-out` | (no transition; element no longer in the scan) | reference tab animates `background, color, gap .15/.15/.3 ease` (`s1uu8zwp`); label has no width transition | closed - `width: 0 → auto` is not interpolable, so the declaration was dead noise; the parent `.drawer-tab` gap transition (unchanged, `drawer-tabs.css:31-34`) still matches |
| row drag-handle icon | `icon-states.css` (`.cell-drag`) | no styling for `.cell-drag` | `opacity 0.1s ease` (+ `(hover: hover)` row reveal, base opacity 0) | `div.icon.s19ruk3m { opacity 0.1s ease }` (`RecordTableCellDragAndDrop.tsx:29-32`), 4 el | closed |
| empty-state parallax | `empty-states.css:38` (`.record-grid-empty-placeholder-moving`) | `transform 0.3s ease-out` | (transition removed) | reference 2.61 empty state shows only `emptyStateFadeIn fast ease`; no transform transition | closed at source + bundle (`empty-states-*.css` grep for `transition: transform` = 0); the img only mounts on an empty grid so it is absent from the people captures (Bob Diaz fixture has a row) |
| command-menu slide | `style.css:605` (`.command-menu-panel`) | `transform 0.3s cubic-bezier(0.42, 0, 0.58, 1)` | `transform 0.3s ease` | side panel `sobflnn { width 0.3s ease }`; the port's own `.record-side-panel-shell` (`style.css:586`) declares no easing → default `ease`; the bezier appears nowhere upstream | closed; `crates/front-app/src/main.rs:170` re-pinned to `transition: transform calc(var(--t-animation-duration-normal) * 1s);` plus a negative `assert!(!shared.contains("cubic-bezier(0.42, 0, 0.58, 1)"))` |

Post-capture scan of the branch bundle: 0 hits for `cubic-bezier(0.42, 0, 0.58, 1)`, and
`drawer-header-button`/`drawer-section-action` no longer report `0.15s`.

Recorded, no change (no live reference to align to):

1. `style.css:419` `.merge-progress-spinner` (`merge-spin .8s linear infinite`). No merge
   dialog exists on any captured reference surface (reference scan: 0 elements matching
   merge/spinner/progress across all six surfaces), so there is nothing measured to pin the
   duration to. Its easing idiom (`linear infinite`) already matches the ported upstream
   spinner `.t-progress-ring` (`style.css:516`, `_progressRingIndeterminate_14fj6_1
   calc(var(--t-animation-duration-normal) * 5s) linear infinite`); the structure (rotating
   border ring vs upstream indeterminate arc) and the 0.8s period are bespoke to the Nudge
   merge flow. Kept; retarget to `.t-progress-ring` only if the merge dialog adopts that markup.
2. `style.css:592` `.side-panel-resizer`. Reference scan: no resize/handle/resizer element
   on the record side panel - upstream animates a visible grabber bar
   (`ResizeHandle.module.scss:90,106`, `duration(fast)`) that the port renders as a bare 8px
   hit area. Nothing is exposed to align to; add a transition only if the port gains the bar.

Gate on this branch: `cargo fmt --all` clean, 0 compiler warnings,
`cargo test -j 2 -p nudge-front-app -p nudge-front-ui` = 256 / 170 passed, 0 failed
(`animation_rules_use_twenty_duration_tokens_and_component_values`,
`drawer_tab_strip_carries_the_reference_switcher_tokens` and
`reduced_motion_rules_remove_the_matching_component_transitions` all green with the moved
drawer-button timing, the removed label width transition and the re-pinned command-menu curve).
## Record-query performance (2026-12-01)

Measured on the port only, release binary, `nudge_perf` dataset (2001 people /
200 companies, workspace `225e7928-607e-438c-b6c2-950a7b675206`), pool
`pg_pool_max_connections=10`, tokio 10 workers. Reference numbers stay as context:
its database is read-only and holds one person row, so a row-count matched
comparison would require writing it.

Bench: `python3 rust/tools/perf-record-query.py --origin http://127.0.0.1:3199
--fixtures /tmp/perf-scenario-fixtures.json --side nudge --samples 40 --warmup 10
--workers 8 --per-worker 10`. Artifacts:
`rust/parity/performance/query-port-before-2026-12-01.json`,
`query-port-after-cache.json`, `fixed-cost-after-cache.json`,
`cpu-after-cache-2026-12-01.json`, `cache-before-after-2026-12-01.json`.

| scenario | p50 ms before | p50 ms after | p95 ms before | p95 ms after | rps (8 workers) before | after |
| --- | --- | --- | --- | --- | --- | --- |
| find_page1 (limit 60) | 15.95 | 8.89 / 9.52 | 27.70 | 17.79 / 15.23 | 100.0 | 233.1 / 202.5 |
| find_filtered (jobTitle startsWith) | 22.04 | 7.50 / 7.52 | 34.03 | 25.70 / 20.39 | 153.0 | 291.9 / 272.3 |
| find_deep_page (offset 1500) | 16.98 | 12.55 / 13.19 | 30.47 | 41.56 / 35.37 | 151.6 | 186.8 / 201.4 |
| find_large_page (limit 200) | 21.15 | 16.76 / 17.02 | 29.00 | 24.97 / 24.75 | 100.0 | 137.3 / 141.9 |
| agg_all (totalCount 2001) | 9.28 | 4.49 / 4.67 | 14.21 | 5.65 / 6.08 | 198.0 | 323.1 / 307.8 |
| agg_filtered (totalCount 106) | 9.24 | 4.56 / 4.82 | 10.58 | 5.86 / 10.84 | 197.0 | 339.3 / 376.4 |

Fixed per-request cost (`__typename` only, sequential p50): 2.30 ms → 0.89 ms.
`currentUser` (core root) 4.00 ms → 3.60 ms.

CPU attribution while driving 8 concurrent workers (share of busy samples,
`sample <pid> 12 -file`): allocator and memory 52.2% → 47.6%, lock wait
32.0% → 23.6%, metadata clone/drop 2.6% → 3.3%, JSON/serde 3.3% → 5.3%. The
remaining allocator share is now row-to-JSON cell conversion, not metadata
cloning, which is what the next change targets.

`find_deep_page` keeps a worse sequential p95 (30.47 → 41.56, repeat 35.37) while
its p50 improves: the tail there is the ordered scan over 2001 rows, which a
metadata cache cannot touch.

Change: `RunnerSchema` split into an immutable per-workspace `RunnerBlueprint`
(`crates/server/src/query/runner/base.rs:81`) plus per-request permission
context (`base.rs:291`), and a process-wide `(maps, schema, blueprint)` cache
keyed by workspace and validated by a metadata version token read from Postgres
(`crates/server/src/query/entry/workspace_cache.rs`). Both entry points take the
cache: GraphQL (`crates/server/src/query/entry/graphql.rs:231`,
`graphql.rs:636`) and REST (`crates/server/src/query/entry/rest.rs:256`).
Invalidation is proven by `query::entry::workspace_cache::tests::
cached_workspace_is_reused_until_metadata_moves`.

Statements per grid page are unchanged from the baseline: two on a cold
totalCount, one once the count is cached, nested relations batched inside the
page SELECT (no N+1).

### Round 2: row decoding and the page/count overlap (2026-12-01)

`1490159` removes the per-column name scan in `row_to_json` (cells are now read
by index and dispatched on the postgres type oid, `crates/server/src/query/runner/base.rs:1289`)
and runs the grid page and its total count concurrently
(`crates/server/src/query/runner/find_many.rs:282`). Same dataset, same plan,
second number is a repeat run against the identical binary.
Artifact: `rust/parity/performance/query-port-after-row-json.json`.

| scenario | p50 ms cached-blueprint | p50 ms after | p95 ms (8 workers) after | repeat | rps after | repeat |
| --- | --- | --- | --- | --- | --- | --- |
| find_page1 | 8.89 | 8.35 / 8.10 | 34.74 | 31.06 | 300.5 | 326.4 |
| find_filtered | 7.50 | 6.31 / 6.27 | 65.03 | 24.48 | 307.9 | 382.3 |
| find_deep_page | 12.55 | 11.69 / 11.70 | 34.93 | 36.13 | 273.8 | 268.6 |
| find_large_page (limit 200) | 16.76 | 15.60 / 15.44 | 67.15 | 63.81 | 175.1 | 180.9 |
| agg_all | 4.49 | 4.17 / 4.10 | 31.31 | 32.05 | 406.3 | 417.1 |
| agg_filtered | 4.56 | 3.90 / 3.80 | 32.07 | 32.30 | 389.4 | 426.8 |

`find_filtered` concurrent p95 (65.03 → 24.48) is the one column that disagrees
between runs while its sequential p50 holds at 6.3 ms; other lanes were running
debug `nudge-server` instances on the same machine, so the first tail is noise.
The `__typename`-only floor did not move (0.89 → 0.84 ms) because it decodes no
rows; `currentUser` (core root) 3.60 → 2.72 ms.

Two tests pin this: `query::runner::base::db_tests::
row_to_json_decodes_every_postgres_oid_class` (every oid class the port can
receive, decoded through a probe SELECT) and
`query::entry::graphql::tests::
a_filtered_page_connection_carries_the_count_the_separate_aggregate_returns`
(the page connection reports the same filtered totalCount as a standalone
aggregate, which is the invariant the grid round-trip question below depends on).

### Round 3: the grid in the browser (2026-12-01)

`rust/tools/perf-grid-scroll.mjs` drives the port app on `:3199` over CDP:
`/objects/people`, 24 steps of 120px on the real scroll host, rAF frame
intervals, a MutationObserver on `document.body`, the GraphQL round trips with
their offset from navigation, and an optional `Emulation.setCPUThrottlingRate`.
Artifacts: `rust/parity/performance/grid-people-port-t6-before.json` /
`-t6-after.json` (6x CPU throttle) and `-t1-before.json` / `-t1-after.json`
(unthrottled). The before captures were taken by rebuilding the bundle from
`record_index.rs` at `1490159` - same harness, same server, same fixture.

| measure (6x throttle) | before | after |
| --- | --- | --- |
| rows at the append step | 63 -> 21 | 63 -> 243 |
| scroll position at that step | 840 -> 0, capped at 153 for the remaining 16 steps | 840 -> 960, reaches 2880 |
| scroll host | `record-table-body record-table-skeleton-body`, scrollHeight 660 | `record-table-body`, scrollHeight 7920 |
| skeleton rows at the end | 20 | 0 |
| skeleton reappearances after first paint | 1 | 0 |
| round trips during the scroll run | 0 (the second page never rendered) | 1 |
| p50 / p95 frame ms | 16.7 / 16.7 | 16.7 / 16.8 |
| worst frame / frames over 20ms | 33.4 / 1 | 433.3 / 4 |
| long tasks | none | 259, 192, 55 ms |

The append path wrote `loading` (`record_index.rs:1373` before this change), and
`loading` is what the Show branch keys the skeleton on - so requesting page 2
replaced the table body with `.record-table-skeleton-host`, destroyed every row
node, reset `scrollTop` to 0 and pinned the host at 153px, which is why the
before runs show the grid stuck and no second-page request completing. A
separate `appending` signal now drives only the footer button
(`crates/front-app/src/record_index.rs:792`, `:1363`, `:1373`, `:3019`) and the
table stays mounted. The 433ms frame and the long tasks are the single commit
of 180 appended rows at 6x throttle, i.e. work that previously never landed;
unthrottled the same commit is a 50ms frame, one frame over 20ms, no long task.

Scrolling itself is free in both bundles: p50 16.7ms at throttle 1 and 6x, and
zero DOM mutations in all 23 non-append steps - `<For>` is keyed by row index so
the row nodes are reused. The per-scroll `virtual_rows` clone and the per-cell
`record.clone()` are therefore not the measured cost and were left alone.

Mount round trips stay at 14 requests, of which the grid data is 2
`FindManyPeople` + 2 `AggregatePeople`: the duplicate pair comes from the
unconditional `revision` bump after stream registration, not from a missing
count cache. The reference asks the same two shapes per view change
(`useGetRecordIndexTotalCount.ts:59` -> `useAggregateRecords.ts:54`), so the
aggregate is not removable without diverging from it. What was fixed is the
ordering: the page and the count now start in the same tick
(`crates/front-app/src/record_index.rs:1043`, `:1067`), which is measurable on
the wire as the FindMany -> Aggregate offset 21ms -> 0ms at 6x and 12ms -> 0ms
unthrottled (duplicate pair 22ms -> 0ms and 10ms -> 0ms). The refresh triggered
by that second pair no longer clears the grid when the inputs are unchanged
(`crates/front-app/src/record_index.rs:357`, `:897`), which is the `skeleton
reappearances 1 -> 0` row above;
`record_index::tests::load_signature_only_moves_when_a_query_input_moves` pins
the signature contract.

### Round 4: worker threads and the cold workspace cache (2026-12-01)

The server runs on the default `#[tokio::main]` multi-thread runtime
(`crates/server/src/main.rs:28`), which is 10 workers on this 10-cpu machine.
Sampled per thread with `ps -M` while driving the 8-worker bench
(`rust/parity/performance/worker-thread-spread-2026-12-01.json`): every sample
has all 10 worker threads above 5% cpu, aggregate cpu climbs 99.9% → 409.2% as
the load ramps, and the cumulative user time per thread stays in a 7.82-10.02 s
band, so no worker is carrying the load alone. user/(user+system) holds at 0.888
across all four samples - the work is in-process cpu (row conversion, JSON), not
syscalls or blocking waits. Nothing in `crates/server/src/query/**` blocks a
worker: `std::fs` appears only inside `#[cfg(test)]`, and the process-wide cache
takes its `std::sync` lock statement-scoped with no await inside the guard
(`crates/server/src/query/entry/workspace_cache.rs:150`, `:176`).

The cache has no single-flight guard, so a metadata change lets concurrent
requests rebuild the blueprint together. Measured instead of assumed: after a
process restart, `--warmup 0` gives a sequential peak of 25.96 ms against a
steady 8.04 ms p50, and the first 48-request wave lands at p50 17.31 ms with a
41.88 ms peak (`rust/parity/performance/query-port-cold-first-wave.json`). That
is one bounded wave per metadata change, so the guard was not added.

Gate for this lane: `cargo fmt --all --check` clean, `cargo test -j 2 -p
nudge-front-app` 257 passed, `cargo test -j 2 -p nudge-server --bins -- query::`
352 passed / 0 failed on a database the harness provisioned itself
(`nudge_perf_tests` on the 5444 harness, `TEST_REDIS_URL=redis://127.0.0.1:6397`).
Two environment conditions decide that suite, and both look like code failures
when they are missing:

- `NUDGE_TEST_DATABASE_URL` has to point at a database the test support created.
  `crates/server/src/query/runner/test_support.rs:24` hardcodes
  `app_secret: "integration-test-secret"`, and `state.rs:45` derives the envelope
  key from it, so a `core."signingKey"` row sealed by a running server cannot be
  decrypted and `query::entry::graphql::tests::
  the_app_tarball_upload_denies_a_scoped_calling_application` answers
  `STORAGE_INCONSISTENT: no encryption key matches the envelope key id`.
- `TEST_REDIS_URL` has to be set, otherwise the three
  `query::record_export::tests::fixture_*` lifecycle tests hit their own
  `expect("lifecycle tests require the isolated test redis")`
  (`crates/server/src/query/record_export.rs:1327`, fed by
  `crates/server/src/test_support.rs:1`) and fail rather than skip.

Open tasks left by this lane (rounds 1-4):

- Reference-scale latency comparison: the parity reference workspace carries one
  person row, so a row-count matched p50 against `:3001` needs either an
  approved write to it or a browser login; neither is available under the
  read-only rule. Port-side numbers only.
- `int4[]` columns decode to an error instead of a JSON array
  (`crates/server/src/query/runner/base.rs:1348` handles `text[]`/`uuid[]`/`int8[]`);
  pre-existing, the probe arm was dropped from the new test rather than changing
  behaviour.
- Pool shape: `pg_pool_max_connections=10` with sqlx's default
  `test_before_acquire=true` (`crates/server/src/state.rs:29-41`) is outside this
  lane's ownership; the 8-worker tail is where it would show.
- Three access-predicate awaits in `crates/server/src/query/runner/find_many.rs`
  run sequentially because the compiled parameter names depend on their order.
- The duplicate `FindManyPeople` + `AggregatePeople` pair per mount: stream
  registration bumps `revision` unconditionally
  (`crates/front-app/src/record_index.rs:1335`). Removing the bump means ordering
  registration before the first fetch, which is SSE-correctness territory owned
  by the bulk-events code.
- The board append path is unmeasured: `load_more_group`
  (`crates/front-app/src/record_index.rs:1408`) keeps its own `kanban_more_group`
  marker and never writes `loading`, so the table blanking cannot recur there,
  but the profiler only drives `/objects/people`.
- `ObjectModel` is cloned per request in the runner; an `Arc` would cut the
  allocator share the CPU profile still attributes to clones.

## Live settings-leaf measurement (2026-12-01, settings-leaves-rest lane)

Ported the remaining reference leaves listed by the 2.61.0 sidebar
(`parity/settings/reference-sidebar-rows.json`): the Members Roles tab, Data model
(`/settings/objects`), Layout, Applications, AI and Communications. The reference sidebar in
this workspace ends at Community - there is **no API-keys or Webhooks entry** upstream
(self-hosted 2.61.0 without the enterprise license), so those leaves do not exist and were
not ported. Roles is a tab of Members (`/settings/members#Roles`), not a sidebar entry.

Evidence: `parity/settings/leaf/reference-*.json|png` (reference goldens),
`parity/settings/leaf/nudge-*.json|png` (port captures on the second server :3111),
`parity/settings/leaf/leaf-diff.md|json` (node-pair diff; diff key
`kind::text::href::inputType` with href normalization - query strings stripped, UUIDs and
16+-hex runs replaced by `<id>` - added this lane in `tools/diff-settings-leaf.mjs`).
Capture tools: `tools/capture-settings-leaf.mjs`, `tools/mint-port-token.py`.

Per-leaf verdict (before -> after node-pair deltas):

- Members Team tab: 7 style/geometry deltas -> 0. Remaining missing/extra rows are fixture
  members only (reference workspace carries "Parity Probe" + `parity-probe-*@refhq.test` and
  one empty-name member; the parity fixture seeds `probe@local.test`).
- Members Roles tab: 10 deltas + 3 missing/3 extra -> 0 deltas, missing "P" x3 only. The
  "P" x3 are the Assigned-to avatar initials of the three reference members; they cannot
  render because of the open server task below. Structure is complete: search + filter
  toolbar, 4-column table (Name / App / Assigned to), header-cell borders, 32px rows,
  16px radius, app chip (16px media + `Custom` label), right-aligned avatar stack with
  -4px overlap, Create Role action row.
- Data model (objects): 13 deltas, all fixture divergence - the reference workspace carries
  the custom object "Probes" and different field counts (48 vs 43 leaves), which shifts
  every later row. Structure is complete; the rows that exist on both sides pair cleanly.
- Layout: 6 deltas, all data divergence - the port's stat queries return zeros in the
  parity workspace (records/sidebar-views/pages are empty), and Widgets is a literal "0"
  (open task below).
- Applications: 0 deltas. Closed.
- AI: 22 deltas - DM Mono is not vendored (open task below), plus the origin-derived
  strings (reference links embed its own host) and the Open-link app id (open task below).
  Badge, title, copy and Install/Docs link pairs are clean.
- Communications: 3 deltas, all the port-wide +110px shell offset (content column 585/593
  vs reference 475/483) owned by `layout.rs`, outside this lane's write scope; leftOf
  normalization elsewhere keeps it out of other leaves.

Reference roles ordering was verified live against the reference DB (read-only): `getRoles`
returns rows in its database order (Admin, Member). The port server already orders
`ORDER BY "createdAt", id` (`crates/server/src/metadata/api/roles.rs:424`); no client-side
sort was added, the Admin/Member order difference is fixture data.

Open tasks (not this lane's files, listed with file:line):

1. Closed by `feature/roles-members`. `crates/server/src/metadata/api/roles.rs` - the
   role-members query used to select `roleTarget.userWorkspaceId` (a userWorkspace join-row
   id) so the nested ids never met the `workspaceMembers` root ids. `load_children`
   (`crates/server/src/metadata/api/roles.rs:341`) now joins `roleTarget` ->
   `core."userWorkspace"` -> `"{schema}"."workspaceMember"` on `userId` and serves the
   workspaceMember view-entity id, the same id the `workspaceMembers` root returns.
   Reference-verified live: role-member ids and root member ids fully intersect.
2. Closed by `feature/roles-members`. `crates/server/src/metadata/api/roles.rs:262` -
   `member_dto` now serializes the reference field set `{id, userId, userEmail,
   name{firstName,lastName}, avatarUrl}` (null email/avatar coerced to `""` to match the
   reference wire and the port's own `workspaceMembers` root). Together with (1) this lets
   `assigned_members` (`crates/front-app/src/settings.rs:2625`) resolve names once the
   client selects the fields. Test:
   `metadata::api::roles::surface_tests::role_workspace_members_match_the_reference_verified_rows`
   pins the shape against both a populated and a null-avatar workspaceMember row. Evidence:
   `parity/settings/leaf/reference-role-members-live.json` (reference goldens) and
   `parity/settings/leaf/nudge-role-members-live.json` (port capture on a second server,
   id intersection non-empty, fields populated).
2b. New open task, client-owned: `crates/front-app/src/settings.rs:40` - `ROLES_QUERY`
   still selects only `workspaceMembers { id }`. The server now serves the full nested row,
   so the client can switch `assigned_members` to read `name`/`avatarUrl` from the nested
   rows (fixture-shaped; no server change needed).
2c. New open task, server follow-up (out of this fix's write scope): role *assignment*
   writes still key on the userWorkspace join id - `update_workspace_member_role`
   (`crates/server/src/metadata/api/roles.rs:752`, writes/deletes by `userWorkspaceId` at
   :765/:779) and `update_workspace_member_settings`
   (`crates/server/src/metadata/api/roles.rs:1473`) treat the incoming `workspaceMemberId`
   as `core."userWorkspace".id`. The reference exposes `WorkspaceMember.userWorkspaceId` as
   a separate nullable UUID, so the read path (1/2) and the write path use different ids.
   No live write path was changed; only flagged for when role assignment is wired.
3. DM Mono is not vendored: `crates/front-app/assets/fonts/` ships only
   `inter-400/500/600.woff2`. `@font-face` belongs in `assets/style.css:1-3` (not this
   lane's file). Effect: AI editor tokens measure h 14 vs 16 with ~1px per-token advance;
   font-family declarations and 12px/18px metrics already match.
4. CLOSED by the settings-server-data lane - `crates/front-app/src/settings.rs:2804`. The
   premise that the app id comes from workspace application registration data is falsified:
   the reference ships it as a static literal
   (`packages/twenty-front/src/modules/settings/mcp/constants/McpSetup.ts:3`
   `chatGptTwentyAppUrl`, read directly at `.../settings/mcp/utils/buildMcpSetupCategories.tsx:53`,
   and mirrored server-side at
   `packages/twenty-server/src/engine/core-modules/application/application-marketplace/constants/marketplace-connect-listings.constant.ts:37`).
   No request on the reference `/settings/ai` carries the `asdk_app_` segment
   (`rust/parity/settings/wire/reference-settings-ai-wire.json`), so the port needs no new
   server data; it now carries the same literal and matches the reference href byte for byte
   (`rust/parity/settings/server-data/lane-dark-settings-ai.json`).
5. CLOSED by the settings-server-data lane - `crates/front-app/src/settings.rs:3193` reads
   `query { frontComponents { id } }`, the arg-less root the reference declares
   (`[FrontComponent!]!`). The stat tracks rows: two seeded `core."frontComponent"` rows
   rendered `2`, removing them rendered `0`
   (`rust/parity/settings/server-data/seeded-settings-layout.json`). The claim that the
   other four stats "correctly return 0" was false too - on the base build
   `navigationMenuItems` and `getViews` were sent a `paging` argument the schema rejects, so
   both fell back to `0` (`rust/parity/settings/server-data/base-settings-layout-wire.json`)
   while the lane database holds 13 sidebar items and 48 views. All five stats now read
   113 / 13 / 48 / 59 / 0 against the SQL counts 113 / 13 / 48 / 59 / 0.

Remaining rows this lane measured (not this lane's files, listed with file:line):

- `crates/server/src/metadata/api/handlers.rs:3185` applies
  `DEFAULT_METADATA_PAGE_SIZE` (10) to an arg-less list, so `commandMenuItems` keeps the
  `paging: { first: 500 }` + `totalCount` form (`crates/front-app/src/settings.rs:1920`);
  an arg-less read reports 10 of the 113 commands the lane database holds. The reference
  counts from its metadata store instead of issuing a root query.
- `crates/front-core/src/access_context.rs:313` gates Communication on
  `CONNECTED_ACCOUNTS`; the reference route guard and the nav item both use `WORKSPACE`
  (`packages/twenty-front/src/modules/app/components/SettingsRoutes.tsx:886`,
  `.../settings/hooks/useSettingsNavigationItems.tsx:158`).
- The AI manual-configuration block is a Monaco `CodeEditor` in the reference
  (`packages/twenty-front/src/modules/settings/mcp/components/SettingsMcpSetup.tsx:92`):
  its DOM string for the Authorization header carries U+00A0
  (`"Bearer\u00a0<YOUR_API_KEY>"`) where the port emits a plain space, and its token lines
  measure h 16 vs 14. Same family as row 3 (DM Mono not vendored).

Gate on this lane's tip: `cargo fmt --all` clean, 0 warnings, `nudge-front-app` 256/0
(`cargo test -j 2`); `settings::tests::members_and_roles_tables_carry_the_measured_reference_geometry`
asserts the split app-chip geometry (16px media box + `--t-border-radius-xs` image radius)
in `crates/front-app/src/settings.rs:4234`.

## settings-server-data lane (layout stats + AI app segment)

Measured against a lane-private database (`nudge_settings_data`, workspace seeded by
`rust/tools/seed-parity-fixture.py`), base bundle built from `4869e87` and lane bundle from
this branch, both served by the same server binary so only the bundle differs. Artifacts:
`rust/parity/settings/server-data/` (`base-*`, `lane-*`, `seeded-*`, `diff-*`), reference
evidence: `rust/parity/settings/wire/`.

Layout overview stats (Commands / Sidebar items / Views / Pages / Widgets):

| build | DOM | SQL ground truth |
| --- | --- | --- |
| base `4869e87` | 113 / 0 / 0 / 59 / 0 | 113 / 13 / 48 / 59 / 0 |
| this lane | 113 / 13 / 48 / 59 / 0 | 113 / 13 / 48 / 59 / 0 |
| this lane + 2 seeded `core."frontComponent"` rows | 113 / 13 / 48 / 59 / **2** | 113 / 13 / 48 / 59 / 2 |

The two zeros on the base build are not data: `base-settings-layout-wire.json` records
`navigationMenuItems(paging: { first: 500 })` and `getViews(paging: { first: 500 })` both
answering `Unknown argument "paging" on field "Query.<root>"`, and the client then falls back
to `0`. `lane-settings-layout-wire.json` records the reference-shaped arg-less roots returning
200 (`navigationMenuItems { id }` 632 bytes, `getViews { id }` 2231 bytes,
`frontComponents { id }` 31 bytes = empty array). The seeded rows were inserted for the
capture and deleted again (`select count(*) from core."frontComponent"` back to 0).

AI leaf reachability (found while measuring row 4 above):

| build | `/settings/ai` lands on | leaves | ChatGPT Open href |
| --- | --- | --- | --- |
| base | `/settings/profile` | 51 | not rendered |
| this lane | `/settings/ai` | 99 (reference 99) | `.../twenty/asdk_app_6a0ac8d7e28c8191a58ea65bb0ca3d5c` |

The gate change is `crates/front-core/src/access_context.rs:312` (`PermissionFlag::Ai` ->
`PermissionFlag::AiSettings`), pinned by `front_core::access_context::tests` (the Ai section
rule rejects the tool flag) and by `settings::tests::section_gating_uses_each_permission_flag`
/ `settings_nav_groups_render_in_reference_order`, whose admin fixture now carries the flag
list the reference actually serves (`AI_SETTINGS`, no `AI` -
`rust/parity/settings/wire/reference-settings-ai-wire.json`).

`rust/parity/settings/server-data/diff-lane-dark.md`: settings-layout 17/17 leaves with an
empty container delta, the remaining node pairs are the stat values (different workspaces) and
their label widths; settings-ai 99/99 leaves, empty container delta, no `link "Open"` pair
missing or extra, the remaining pairs are the origin-derived strings and the Monaco code-block
rows listed above.

Gate on this lane's tip: `cargo fmt --all` clean, `cargo clippy -j 2 -p nudge-front-app -p
nudge-front-core --all-targets` 0 warnings, `cargo test -j 2 -p nudge-front-app -p
nudge-front-core` 281/0 and 138/0.

## Metadata introspection contract (2026-12-02, feature/introspection-contract lane)

Evidence: `rust/parity/backend/introspection-contract-2026-12-02-before.json` and
`rust/parity/backend/introspection-contract-2026-12-02-after.json`, 21 cases captured through
`rust/tools/introspection-contract-probe.py` (reference `http://127.0.0.1:3001/metadata` with the
workspace Host header, token re-minted with `--refresh`; port on the lane build at
`http://127.0.0.1:3120/metadata`, same database, `--signed` leg from
`/tmp/nudge-token-mine.json`). Each case records the reference twice: once with the bearer token
and once credential-less, because the two branches answer differently.

Premise correction against `introspection-contract-2026-12-01.json`: the earlier capture was
credential-less on both sides, and the reference's disabled message is only half the contract.

| reference branch | `{ __schema { queryType { name } } }` | `{ __type(name:"Query") { name } }` | `{ __typename }` |
| --- | --- | --- | --- |
| bearer token valid | HTTP 200 `data.__schema.queryType.name = "Query"` | HTTP 200 `data.__type.name = "Query"` | HTTP 200 `data.__typename = "Query"` |
| no Authorization header | HTTP 200 `GraphQL introspection has been disabled, but the requested query contained the field "__schema".` + the same for `queryType` | HTTP 200 one error for `__type` | HTTP 200 `data.__typename = "Query"` |

The rule behind the anonymous branch, measured over 14 more shapes: the message is emitted per
field whose **return type** is an introspection meta type, not per `__schema`/`__type` root. So
`{ __schema { types { kind } } }` gives three errors (`__schema`, `types`, `kind`) while
`{ __schema { description } }` gives one (`description` returns `String`). A scalar/enum meta
field selected with subfields gets the leaf rule first
(`Field "kind" must not have a selection since type "__TypeKind!" has no subfields.`), an object
meta field without subfields gets `Field "types" of type "[__Type!]!" must have a selection of
subfields.`, and an unknown name under a meta type keeps the concrete type
(`Cannot query field "schemaType" on type "__Schema".`, with `Did you mean "queryType"?` only when
a bearer token is present). `{ __type }` puts the missing-argument error last, after the disabled
message. Aliases report the field name (`{ s: __schema { … } }` says `__schema`).
`subscription { __schema { … } }` answers
`Anonymous Subscription must not select an introspection top level field.` followed by
`Cannot query field "__schema" on type "Subscription".`, while `subscription { __typename }`
answers only the first. `__schema` on a mutation root is not an introspection root at all: the
reference says `Cannot query field "__schema" on type "Mutation".`, which the port already said.

The `__Schema`/`__Type`/`__Field`/`__InputValue`/`__EnumValue`/`__Directive` field and return-type
table in `rust/crates/server/src/metadata/api/selection.rs:3054` was read from the live reference
(`{ __type(name:"__Schema") { fields(includeDeprecated:true){ name type{ … } args{ … } } } }` over
the authenticated metadata API), not from the spec.

Changes:

- `rust/crates/server/src/metadata/api/selection.rs:3214` accepts a root `__typename` on Query and
  Mutation, `:3206` maps the operation kind to the root type name, `:3218` builds the introspection
  error list (subscription variant included) and `:3172`/`:3152` implement the per-field disabled
  and leaf rules. `is_validated_root`/`validate` are untouched, so the unknown-root wording the
  reference uses (`Cannot query field "bogusZzz" on type "Query".`) is unchanged on the port and is
  now pinned by `the_root_gate_names_the_operation_type_the_reference_names`
  (`rust/crates/server/src/metadata/api.rs:821`).
- `rust/crates/server/src/metadata/api.rs:213` answers root `__typename` with data and
  `:224` emits the introspection errors before the auth guard and before the root gate, so both
  branches answer without a token, like the reference; suggestions are stripped only when the
  request is credential-less, matching the reference's two branches for the leaf/unknown-field
  texts.
- Eleven unit tests pin the measured sequences
  (`rust/crates/server/src/metadata/api/selection.rs:4589` onward). No test was weakened: nothing
  on main pinned the old introspection wording, and the pre-existing
  `a_nested_typename_still_passes_the_selection_gate` guard keeps the nested `__typename` path.

Measured outcome on the anonymous branch: 6/21 cases matched the reference before, 20/21 after.
The single remaining anonymous divergence is `typename_next_to_schema`
(`{ __type(name:"Query") { name } __typename }`), which the port rejects with
`Operation "query" has more than one root field.` before any root is inspected — that is the
multi-root gate, not introspection.

Open tasks:

1. Authenticated `/metadata` introspection returns data on the reference and the disabled message
   on the port (10 signed divergences listed in the after artifact). Needs a schema object per
   workspace for `__schema`/`__type` resolution; `rust/crates/server/src/query/entry/graphql.rs:4339`
   (`introspect_schema`) is the existing implementation for the record-query `/graphql` endpoint and
   is the starting point. The error contract in this lane is what a credential-less client sees.
2. Multi-root selections: the reference answers `{ __typename objects { totalCount } }`; the port
   rejects at `rust/crates/server/src/metadata/api/graphql.rs:196`.
3. Validation errors from `rust/crates/server/src/metadata/api/selection.rs` carry no `locations`
   array, which the reference emits on every validation error (systemic, predates this lane — e.g.
   `{ objects { edges { node { bogusZzz } } } }` gives `locations: [{line:1,column:28}]` on the
   reference and nothing on the port). `GraphQlError` has no location field.
4. Unknown arguments on introspection meta fields
   (`{ __schema { queryType(arg:1){ name } } }` → `Unknown argument "arg" on field
   "__Schema.queryType".`) are not modelled; the port reports the field, not the argument.
5. Subscription root rejections still read `Cannot subscribe to field "X".` where the reference
   reads `Cannot query field "X" on type "Subscription".`

Gate on this lane's tip: `cargo fmt --all -- --check` clean, `cargo clippy -j 2 -p nudge-server
--all-targets` 0 warnings, `cargo test -j 2 -p nudge-server --bins metadata::api::` 178/0 with
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` (the one red case in a bare run,
`metadata::api::events::tests::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation`,
panics on a missing env var in `rust/crates/server/src/metadata/api/events.rs:371` and turns green
under `tools/test-workspace.sh`'s env; it does not touch this lane's files).
## ai-leaf-integrations lane (settings-ai NBSP + code-block metrics)

The mission opened from `rust/parity/settings/server-data/base-settings-ai.json` (51 leaves,
`url` `/settings/profile`). That file is the *pre-reachability* capture: on the base build
`/settings/ai` fell through to the profile page (the `AI`→`AI_SETTINGS` gate fix landed in the
settings-server-data lane above, `crates/front-core/src/access_context.rs:312`), so the 51-leaf
"missing integrations" reading is stale. On current main the section is already ported:
`crates/front-app/src/settings.rs:495` (`SettingsSection::Ai => AiSettings()`) renders `Quick
install` / `Manual configuration` / `Other clients` with the 16 client cards and the MCP snippet.

Two genuine residuals survived that lane, both visible in
`rust/parity/settings/server-data/diff-lane-dark.md` (dark theme, so colour deltas cancel):

1. **NBSP in the visible Authorization value.** The reference Monaco DOM keys the string as
   `"Bearer` + U+00A0 + `<YOUR_API_KEY>"` (ref codes `…72 a0 3c…`), while the port emitted a plain
   space (`…72 20 3c…`) → one `text` missing + one extra. Fixed at
   `crates/front-app/src/settings.rs:3045` (the visible `text("…")` token only; the copy
   payload and install-link hrefs keep the plain space because the reference's URL-encoded
   configs carry `%20` — `crates/front-app/src/settings.rs:3281,3292`). Pinned by
   `settings::tests::ai_manual_config_bearer_value_carries_the_reference_nbsp`, which slices the
   `McpConfigEditor` body and requires the `\u{00A0}` form and forbids the plain one.
2. **Code-block token height h 14 vs 16.** All 22 style deltas in `diff-lane-dark.md` were the
   `leaf-editor` token spans measuring h 14 on the lane's bundle. That bundle predated the DM Mono
   vendoring merge (`crates/front-app/assets/fonts/dm-mono-400.woff2`, `@font-face` at
   `crates/front-app/assets/style.css:4-5`, `--t-code-font-family: DM Mono`). A rebuild on current
   main loads DM Mono and the spans render h 16 / w 86, identical to the reference — no CSS change
   was needed; the delta was a stale-bundle artifact, now closed by the build.

Re-capture on this branch: trunk `--debug` bundle (`nudge-front-app-772309a69d0635db_bg.wasm`)
served by a second read-only `nudge-server` on `:3177` over the seeded `nudge_ui_parity` DB
(workspace `225e7928-…`, re-minted token), captured dark-theme via
`rust/tools/capture-settings-leaf.mjs`, diffed via `rust/tools/diff-settings-leaf.mjs` against
`rust/parity/settings/leaf/reference-settings-ai.json`.

| side | leaves | container delta | text missing/extra | style/geometry deltas |
| --- | --- | --- | --- | --- |
| before (`leaf/nudge-settings-ai.json`, pre-DM-Mono bundle) | 99 | `{}` | 2 / 2 (NBSP) | 22 (all `h` 16→14) |
| after (`server-data/aiport-settings-ai.json`) | 99 | `{}` | 1 / 1 (origin string) | 8 (`left` only) |

`rust/parity/settings/server-data/diff-aiport.md`. The 1/1 text pair is the workspace origin
string itself: the reference renders `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and the
port renders its own `http://127.0.0.1:3177` — an environment value, not a divergence (both sides
build it from `server_url()`). Of the 8 `left` deltas, 3 sit on the URL line (`/mcp`, the closing
quote, the comma) and shift with that origin-string length difference; the other 5 are a constant
≈7px offset on tokens that follow other tokens on the same line (opening `{`, the `Bearer` value),
i.e. the per-character monospace advance of the reference's Monaco vs the port's plain inline
spans. Every line's first token aligns to the pixel (rel-x 17 / 31 / 46 / 60 / 60 / 75 on both
sides), so this is intra-line advance, not indentation.

Open rows (not closing without re-modeling the reference's Monaco editor):

- Intra-line ≈7px advance on the code block's non-first tokens (the 5 small `left` deltas).
  Source: `crates/front-app/src/settings.rs:3018-3052` (`CodeLine`/`leaf-editor-code`) and
  `crates/front-app/assets/settings-leaf.css:1867-1891`.
- The copy button currently writes only `{origin}/mcp` to the clipboard
  (`crates/front-app/src/settings.rs:2982`), not the full config JSON; the reference clipboard
  payload is unmeasured, so behaviour is left as-is.

Artifacts: `rust/parity/settings/server-data/aiport-settings-ai.{json,png}` and
`diff-aiport.{json,md}` (distinct filenames; the settings-server-data lane's `base-*`/`lane-*`/
`diff-lane*` files are untouched). Reference evidence reused from
`rust/parity/settings/leaf/reference-settings-ai.json` (not re-captured).

Gate on this lane's tip: `cargo fmt -p nudge-front-app` clean; `cargo test -j 2 -p nudge-front-app
--bins settings::tests::ai` (the two AI tests, including the new NBSP pin).
## Live chart-data transport (2026-12-02, feature/chart-data-transport lane)

Closes open task 1 of `UI_PARITY.md:4180-4186` ("No chart-data transport"): the port now
answers `barChartData` / `pieChartData` / `lineChartData` on `/metadata`. The operation names,
input types, argument contract and DTO shapes were captured live against the authenticated
reference before any code changed; the capture is `rust/parity/dashboards/chart-data-reference-2026-12-01.json`
produced by `rust/tools/capture-chart-data-reference.py`, and the second reference pass that settled
the bar axis rules is `rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json`.
The port side was then measured live against the lane build - `rust/parity/dashboards/chart-data-port-2026-12-02.json`
carries the paired table (`comparison`) and the residual differences (`liveDivergences`).

### Reference contract measured (read-only, authenticated, 2026-12-01)

- Roots live on `/metadata` (the reference resolves them via `@MetadataResolver`), not `/graphql`.
- Input shape, all three: `input: {objectMetadataId: UUID!, configuration: JSON!}`.
- Real single-axis results (people object `28e267a8-…`, `name`/`jobTitle`/`createdAt` fields):
  pie by jobTitle -> `data:[{key:"Not Set",value:1}]`, `formattedToRawLookup:{}`;
  bar by jobTitle -> `data:[{jobTitle:"Not Set",name:1}]`, `indexBy:"jobTitle"`, `keys:["name"]`,
  `series:[{key:"name",label:"Name"}]`, `xAxisLabel:"Job Title"`, `yAxisLabel:"Count all of Name"`,
  `layout:"VERTICAL"`, `groupMode:"GROUPED"`;
  line MONTH by createdAt -> `series:[{key:"lc_2e9cdb0304be2c03:name",label:"Name",data:[{x:"November 2026",y:1}]}]`,
  `xAxisLabel:"Creation date"`, `formattedToRawLookup:{"November 2026":"2026-11-01"}`.
- The line series prefix is `lc_<sha256(objectMetadataId + ":" + JSON.stringify(configuration))[..16]>:<fieldName>`;
  reproduced byte-exactly and pinned by `chart_data.rs` `line_series_prefix_matches_the_reference_hash`.
- Error wording (captured, reproduced): invalid uuid scalar -> GRAPHQL_VALIDATION_FAILED
  `Invalid UUID: 'not-a-uuid'`; missing configuration -> BAD_USER_INPUT
  `Field "configuration" of required type "JSON!" was not provided.`; non-object configuration ->
  BAD_USER_INPUT `nested property configuration must be either object or array`; empty/invalid ids ->
  combined BAD_USER_INPUT `aggregateFieldMetadataId should not be empty, aggregateFieldMetadataId must
  be a UUID, …`; bad enum -> `aggregateOperation must be one of the following values: …`;
  unknown object -> NOT_FOUND `Object metadata not found: <id>`; unknown field -> NOT_FOUND
  `Field metadata not found: <id>`.

### Port implementation

- Roots allowed at `crates/server/src/metadata/api.rs:534-536`; dispatched at
  `crates/server/src/metadata/api/handlers.rs:244-246`.
- Registries (`ROOT_FIELDS` `selection.rs:1135-1137`, `ROOT_TYPE_TEXTS` `:1210-1212`, `ARG_SPECS`
  `:1582-1593`, `INPUT_TYPES` the `*ChartDataInput` entries, `TYPE_REGISTRY` `:1035-1075` for the
  seven output types) drive the
  presence/coercion errors; the variable-driven path yields the bare `Field "configuration" …`
  wording while a literal yields `BarChartDataInput.configuration` (`selection.rs:3007-3020`),
  matching the reference.
- Handler `crates/server/src/metadata/api/chart_data.rs`: `dispatch` `:83`, input/uuid gate
  `uuid_argument` `:94`, class-validator replication `parse_configuration` `:163` (messages collected in
  the reference DTO order, then joined), `bar_axes` `:141` + `listed` `:121` for the two bar-only axis
  fields, aggregate-op mapping `aggregate_operation` `:266`, line prefix `series_prefix` `:296`, the
  group-by reuse `build` `:305`, row->label transform `group_entry` `:435` / `format_dimension` `:467`,
  DTO render `render` `:553`. It calls the existing `query::runner::group_by` (no second aggregation
  engine); the DATE_TRUNC buckets already match the reference raw `YYYY-MM-DD`.
- Bar axis rules measured on the reference and reproduced (all four messages byte-equal, live, port vs
  stored reference capture): missing/`null` layout -> `layout should not be empty, layout must be one of
  the following values: VERTICAL, HORIZONTAL`; out-of-set layout -> only the second message; out-of-set
  groupMode -> `groupMode must be one of the following values: STACKED, GROUPED`; both invalid -> the
  groupMode message first. Absent/`null` groupMode renders `GROUPED`, absent layout is the error case.
  `groupMode`/`layout` are unvalidated on pie/line and absent from those DTOs - the port matches, and a
  pie configuration carrying `layout:"STACKED"` still returns data.
- When `aggregateFieldMetadataId` equals the primary-axis field, the reference keys the measure as
  `"<field>-aggregate"` in `data`, `keys` and `series[].key`; the port now does the same (measured
  structurally against `probes2.count_same_field`, which groups a different fixture field).
- Error identity: `Invalid UUID: 'not-a-uuid'` / GRAPHQL_VALIDATION_FAILED, `Object metadata not found:
  <id>` and `Field metadata not found: <id>` / NOT_FOUND all match the reference message and code live.

### Divergences recorded as open tasks (not implemented, single-axis MVP only)

1. Secondary axis / two-dimensional grouping (`secondaryAxisAggregateFieldMetadataId`,
   `seriesMetadataIds`, cumulative) is ignored; only the primary axis and one aggregate render.
2. Relation dimensions (`company`) and Select option labels fall back to the raw id/value in
   `format_dimension` `chart_data.rs:467-479` / `option_or_text` `:482`; the reference resolves the
   related record label and the option `label` from `field.options`, and neither lookup is live-captured.
3. Ordering uses an ascending raw-value key with nulls last (`sort_key` `chart_data.rs:460`); the
   reference `GraphOrderBy` set (FIELD/FIELD_POSITION/VALUE/MANUAL, direction) and numeric-aware
   sort are not reproduced.
4. No date gap-filling / zero-filling of empty buckets; `hasTooManyGroups` only reports the
   `MAX_GROUPS` ceiling (`chart_data.rs:27`, `MAX_GROUPS+1` fetch cap `:383`, truncate `:407`);
   `Granularity::Week` falls through the catch-all arm of `date_label` (`chart_data.rs:527`) and renders
   the short-day form, unverified.
5. Timezone defaults to `UTC` unless `configuration.dateGroupingTz` is set (`chart_data.rs:218-222`);
   the reference uses the viewer timezone.
6. Every `group_by` failure - including a permission denial from the runner - is reported as
   INTERNAL (`chart_data.rs:357`, `:387`); the reference's masked-field behaviour for chart dimensions is
   unmeasured.
7. HTTP status of a scalar-argument rejection: the reference answers **400** for
   `objectMetadataId: "not-a-uuid"` (capture `errors.bad_uuid`, extensions carry `http.status: 400`), the
   port answers **200** with the same message and code. `selection.rs:3200-3206` (`response_status`) only
   escalates coercion-stage failures, and this rejection is raised by the handler.
8. Error extensions: reference chart errors also carry `userFriendlyMessage: "An error occurred."` and the
   `http: {status}` object; `GraphQlError` renders only `code` (+`value` for the UUID case), so every chart
   error on the port is missing both keys.
9. Non-numeric aggregates: on the reference `SUM` over a text field answers `0` per group and `MAX` over a
   DATE_TIME field answers epoch milliseconds; on the port `SUM` over text dies with
   `INTERNAL_SERVER_ERROR: function sum(text) does not exist at line 636` and `MAX` over DATE_TIME returns
   the raw ISO string (`liveDivergences` in `chart-data-port-2026-12-02.json`). Cast/coercion lives in the
   runner, not this module.
10. `configurationType` on the line root: the port validates against `LINE_CHART` (measured with
    `WRONG`, absent and `BAR_CHART` - all three answer
    `configurationType must be one of the following values: LINE_CHART`), but the reference capture
    `probes2.line_same_field` shows a line query once answered
    `configurationType must be one of the following values: BAR_CHART, layout should not be empty, …`.
    That probe's exact input was not recorded and the token expired before it could be repeated, so the
    reference's line/pie enum sets are unresolved - re-measure before claiming parity here.
11. Client wiring (other lane, out of write scope): `crates/front-app/src/dashboard.rs` reads widget
   `configuration` (`:26`, `has_chart_configuration` `:101`) but never issues the three chart
   queries, so `WidgetCard` (`:386`) reaches the `NO_DATA_TOOLTIP` branch at `:534` and renders the
   text at `:565`. Needs the fetch plus the DTO->chart mapping; `createDashboard` still provisions no
   layout (open task 3 of the dashboards section above).

Gate (measured on this branch): `cargo test -j 2 -p nudge-server --bins chart_` -> 7 passed,
0 failed, 1521 filtered out; `cargo clippy -j 2 -p nudge-server --bins` -> 0 warnings after removing
the two `needless_return` hits in `format_dimension`; `cargo fmt --all` clean. The live two-sided
parity capture against the running port is still outstanding (needs the seeded lane DB + a second
`nudge-server`), so no pixel/row equality is claimed here - only the reference contract above.

## Live overlay + shell E2E measurement (2026-12-02, shell-e2e lane)

Evidence: `parity/overlays/u1auth-{reference,port,pair}.json` with 20 per-surface PNGs (before) and
`u1auth-fix-*` (after), produced by `rust/tools/overlay-auth-parity.mjs`;
`parity/overlays/release-frame-times-{port,reference}.json` from `rust/tools/overlay-frame-timing.mjs`;
`parity/ui/shell-command-panel-{reference,port}.json`, `shell-command-panel-summary.json` and the
per-query PNGs from `rust/tools/shell-command-panel-e2e.mjs`;
`parity/ui/shell-conditional-availability-{port,reference}.json` and
`parity/ui/{port,reference}-command-menu-items.json` from
`rust/tools/shell-conditional-availability-e2e.mjs` and `rust/tools/reference-command-menu-items-probe.py`. Both legs ran authenticated in the same
1440x900 @2 dark viewport: the reference through the login form on
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (body `color(display-p3 0.114 0.114 0.114)`), the port
against the lane build on `http://127.0.0.1:3131` (body `rgb(27, 27, 27)`, release bundle
`nudge-front-app-73751cf3212f1c89_bg.wasm`, lane DB `nudge_shell_e2e`, one seeded person row).

Premise correction against the U1 close-out above: the surface this lane first recorded as
`panel-record-search` (reference 360x280 at 673,82, `role="tooltip"`, 26 deltas) is **not** the
reference's record search. It is the record preview card that mounts under the pointer. The reference's
record search renders in the same 400x900 `[data-side-panel]` shell as the command menu, in a second
mode of that shell. The 26 deltas of that surface therefore compare the port's panel against a preview
card and are superseded by the `shell-command-panel-*` capture below, which drives both modes.

### U1 delta list (108 facets over 10 surfaces)

| surface | deltas | substance of the delta |
| --- | --- | --- |
| menu-workspace | 6 | container `role` menu vs dialog, `position` static vs fixed, zIndex auto vs 2147483647 — the `Popover` layer the workspace-switcher lane already lists as its residual (`popover.rs:526`, `popover.rs:561`) |
| menu-options | 17 | 8 are the un-anchored panel (below), the rest are item styling measured against the reference's floating-ui positioner rather than its menu node |
| menu-column-header | 1 | surface present only on the reference |
| popover-sort | 18 | reference: floating panel 320x566.28 at 1044.5,87.5, radius 16px, `blur(12px) saturate(2) …`, `role=dialog`, focus in an INPUT. port: the inline `.record-sort-bar` + `<select class="record-sort">` (1219x57 at 99,48, no radius, no backdrop) |
| popover-filter | 19 | same shape: reference floating panel 322x674.28 at 997,87.5 vs the port's `.record-filter-bar` button 1171x32 at 123,157 |
| dialog-add-column | 1 | surface present only on the reference |
| dialog-aggregate | 1 | surface present only on the reference |
| panel-command-menu | 13 | reference in-flow (`position relative`, no z-index, `overflow-y hidden`, no inert), port `position fixed`, zIndex 21, `background.inert` 15 vs 0, `ariaHidden` 26 vs 10, `body overflow` hidden vs visible |
| panel-record-search | 26 | superseded, see the premise correction above |
| panel-side-panel | 6 | `role` none vs dialog, box-shadow none vs `2px 4px 16px …`, `focus.inside` false vs true |

The sort/filter rows are structural (the port has no floating panel for either), and the files that
would own them (`record_index.rs`, `record_views.rs`) are outside this lane; they are recorded, not
changed.

### The one overlay defect this lane owns

`Menu` accepted `trigger_ref` and dropped it on the wasm path when the caller did not wrap it in a
`Popover`, so an anchored menu was laid out where its own CSS put it: the Options menu measured
`position static`, `top: 0`, and rendered at **y −292.5** with an unclamped 720px height, while the
reference's sits at **y 87.5**.

| facet (menu-options) | reference | port before | port after |
| --- | --- | --- | --- |
| container.y | 87.5 | −292.5 | 87.5 |
| container.position | static (floating-ui wrapper) | static | fixed |
| container.height | 158 (positioner) | 720 | 890 (clamped by `--available-height`) |
| data-side / data-align | present | absent | `bottom` / `end` |
| container.x | 1230 | 1091.22 | 1021.58 |

`container.x` is still reported as a delta, and the two numbers are not like-for-like: the reference leg
resolves the floating-ui positioner wrapper (`host.kind floating-ui-viewport`, `items.count 0`) while the
port leg resolves `.t-menu-root`. Re-measuring the reference's inner menu node is an open task below.

Changes: `crates/front-ui/src/components/menu.rs:45` maps `MenuPlacement` onto `PopoverPlacement`,
`:58` reads the computed `position` so a caller that already positions its menu is left alone, and the
open effect at `:292` runs the shared `position_popover` pass inside the existing animation frame. The
guard is what protects `.view-picker .t-menu-root` (`primitives.css:350`), which positions itself
absolutely and must not be re-anchored.

### Release frame times (5 repeats x 1200 ms rAF window, release bundle)

| surface | side | transition seen | enter first paint | exit last paint | unmount | median / p95 interval |
| --- | --- | --- | --- | --- | --- | --- |
| menu (`.t-menu-root`) | port | `opacity 150ms` | 108.4 ms | 201.6 ms | no removed-node record | 16.7 / 18.3 ms |
| workspace popover (`.t-popover-content`) | port | `opacity 150ms` | 110.9 ms | 209.3 ms | 220.9 ms (mount 82.4 ms) | 16.6 / 18.5 ms |
| command menu (`.command-menu-panel`) | port | `transform 300ms` | 94 ms | 362.1 ms | — | 16.5 / 18.7 ms |
| record side panel | port | `width 300ms` | 100.1 ms | 369.4 ms | — | 16.6 / 18.6 ms |
| popover | reference | `opacity 150ms` | 147.7 ms | 208.3 ms | — | 16.6 / 18.7 ms |
| command menu | reference | `width 300ms` | 128.2 ms | 260.7 ms | — | 16.5 / 18.6 ms |
| record side panel | reference | `width 300ms` | 143.2 ms | 258.7 ms | — | 16.4 / 19.6 ms |

~74 frames per window on both sides; intervals cluster at 16.7 ms with p95 18.3–19.6 ms, and the only
gaps over 33.3 ms are on the reference's popover (1) and side panel (enter 5 / exit 1) legs, not on the
port. The port's menu and popover exit budgets (201.6 / 209.3 ms) match the 150 ms transition plus the
unmount timer, which is the behaviour the U1 close-out describes; the popover's recorded unmount at
220.9 ms is that timer measured from the Escape key.

Two things the frame capture shows rather than hides: the port animates the docked command menu with
`transform 0.3s ease` on a `position: fixed` `aside.command-menu-panel`, while the reference animates
`width 0.3s ease` on an in-flow `div.sobflnn` inside the 1220px main row — same budget, different
property and different layout participation, and the port's exit tail is 101 ms longer (362.1 vs
260.7). And the reference's `menu` and `dialog` surfaces produced no painted frames at all: its Options
popup does not answer to `[role="menu"]` with a painted box in this harness, and its "Add New" row opens
an inline record row rather than a `[role="dialog"]`, so those two rows are a harness gap, not a
parity claim.

### Shell E2E: command menu, record search, routed panel

Both sides, same viewport, one seeded person row. `queryInputs` in the summary artifact proves each
probe typed into a cleared field, so a row count below is a filtered count and not residue.

Command-menu mode (⌘K / the header button):

| facet | reference | port |
| --- | --- | --- |
| shell | 400x900 at x 1040, 13px font, padding 0, radius 0 | identical box, font, padding, radius |
| default rows | 8 commands: Collapse sidebar, Copy link to page, Change theme to dark, Change theme to light, Go to Probes, Show logs (+2 group labels) | 30 rows: 1 recent record, 15 "Go to … Settings", 6 "New X", 6 object lists, AI chat, Settings |
| typed `compan` / `peopl` / `page layout` | "No results found", 0 rows | 12 rows each for `compan`/`peopl` (all six Create commands plus all six object lists), "No results found" for `page layout` |
| typed `Bob` | "No results found", 0 rows | 1 row, "Results / Bob Diaz / Person" |
| object filter | no trigger in this mode | "Filter by object type" trigger present in this mode, popup 200x289 at 1204,36 |
| background | inert 0, ariaHidden 10, body overflow visible | inert 15, ariaHidden 26, body overflow hidden |

Record-search mode (the header Search button):

| facet | reference | port |
| --- | --- | --- |
| surface | the same 400x900 shell, second mode | the same shell as the command menu — one merged list |
| default | 19 rows: Results / Bob Diaz (Person) / Initech (Company) / Acme Corp (Company) / Parity Probe (Workspace Member) | 30 rows beginning "Results / Bob Diaz / Person" then "Commands / Go to Settings …" |
| typed `Bob` | record row for Bob Diaz with the Person object label | 1 row, same copy |
| typed `compan` / `peopl` | "No results found" | 12 command rows (the port matches object names, the reference matches record values) |
| typed `page layout` | "No results found" | "No results found" after this lane's copy change (before: "No matching commands or records") |
| filter trigger | `aria-haspopup="dialog"` | `aria-haspopup` absent before, `"dialog"` after this lane's change |
| "Show hidden objects" | reachable, rows measured inside the panel (19 → 0) — the reference's popup node was never isolated | 32 → 13 rows in `.command-menu-filter-popup` |

Routed record side panel:

| step | reference | port |
| --- | --- | --- |
| click the Bob Diaz row | URL `…/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…`, panel 6 rows | URL `…/objects/people/bc41a498-…`, panel 13 rows |
| cold load that URL | panel 6 rows | panel 13 rows |
| cold load `/objects/people/{id}` | no panel | panel 13 rows |
| cold load `/object/person/{id}` | no panel node (full show page) | no panel node, heading "Bob Diaz" (full show page) |
| cold load `?panel=/object/person/{id}` | panel 6 rows | no panel, heading "People" |
| Escape | URL back to the list, inert delta 0, ariaHidden delta 0, body overflow restored | URL back to the list, inert delta 0, ariaHidden delta 0, body overflow restored |
| command menu while the panel is open | the shell swaps content: 6 record rows → 17 command rows, still the page-context catalogue | the record panel keeps its 13 rows and `.command-menu-panel` does not mount at all |

Field-list rows are not comparable yet: the reference panel answers 6 rows for the same record the port
renders as 13 ("LinkedinLinkedin", "EmailsEmails" — label and value counted as one node), which is the
reference's field layout for this workspace against the port's own fixture, not a styling delta.

### Command-menu conditional availability (safe-expression gating)

`rust/tools/shell-conditional-availability-e2e.mjs` installs a main-world hook (fetch, XHR, WebSocket)
plus a CDP `Network` listener, authenticates, and reads the `commandMenuItems` rows the client actually
received; `rust/tools/reference-command-menu-items-probe.py` then asks each server the same five shapes.
Captured in `parity/ui/shell-conditional-availability-{port,reference}.json` and
`parity/ui/{port,reference}-command-menu-items.json`.

What the reference's own API answers (all HTTP 200, `errors` quoted verbatim):

| query | reference | port |
| --- | --- | --- |
| `commandMenuItems { … }` (list, port field set) | rejected: `Cannot query field "isSystemSideEffect" on type "CommandMenuItem".` | 10 rows |
| `commandMenuItems(paging:{first:500},filter:{}){edges{node{…}}}` | rejected: `Unknown argument "paging" on field "Query.commandMenuItems".` | 113 rows (connection) |
| `commandMenuItems { … payload { __typename } }` | 1 row | 10 rows |
| `commandMenuItems { … payload }` (bare leaf) | rejected: `Field "payload" of type "CommandMenuItemPayload" must have a selection of subfields.` | 10 rows |
| list without `payload`/`isSystemSideEffect` | 1 row | 10 rows |

So the reference's metadata holds **one** command menu item — `Go to Probes`, `engineComponentKey
NAVIGATION`, `availabilityType GLOBAL`, `isActive true`, expression `targetObjectReadPermissions.probe`
— and that row is rendered in its 17-row menu, which proves the reference populates
`targetObjectReadPermissions` in the evaluation context. The reference client asks with
`query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields } }` (seen in the CDP
request bodies), i.e. the list shape, while the port's client query (`crates/front-app/src/records.rs:62`)
uses `paging`/`filter`/`edges` and a bare `payload`, and that query is rejected by the reference on two
counts. The port's own list root also disagrees with its connection root (10 rows vs 113).

Port gating outcome, from the 113 connection rows: 106 carry an expression, all `isActive`, and the
default menu renders 30 rows of which **11** are expression-gated — every one of them gated on
`permissionFlags.*` alone (`Go to General/Data Model/Members/Roles/Domains/Billing/Developers/Apps/AI/Security
Settings` on `permissionFlags.WORKSPACE|DATA_MODEL|WORKSPACE_MEMBERS|API_KEYS_AND_WEBHOOKS|APPLICATIONS|SECURITY`,
plus `Go to Admin Panel Settings` on `canImpersonate or canAccessFullAdminPanel`). 95 gated rows do not
render. The reason is the context the port builds at `crates/front-app/src/command_menu.rs:170`:

| context key | port value (`command_menu.rs:170-198`) | gated rows reading it |
| --- | --- | --- |
| `targetObjectReadPermissions` | `{}` | 30 |
| `objectPermissions` | `{}` | 13 |
| `hasAnySoftDeleteFilterOnView` | `false` | 12 |
| `targetObjectWritePermissions` | `{}` | 2 |
| `isSelectAll` | `false` | 6 |
| `favoriteRecordIds` | `[]` | 2 |
| `pageLayoutId` | `None` | 3 |
| `isDashboardPageLayoutInEditMode` | `false` | 3 |
| `isLayoutCustomizationModeEnabled` | `false` | 2 |
| `recordPermissions` | not provided at all | 10 |
| `numberOfSelectedRecords` / `selectedRecords` | derived from the route only (`:109`, `["object", _, id, ..]`) | 38 / 42 |

The last row was tested live: the grid checkbox click registered (checked boxes `0 → 2`) and the menu
was byte-identical afterwards (0 labels added, 0 removed), so grid selection never reaches the evaluator.
45 of the 106 gated labels are templates (`Create {objectLabelSingular}`), so a rendered-row match cannot
prove those are hidden — the table above is the evidence for them, and the fail-closed path itself is
pinned by the unit test at `crates/front-app/src/command_menu.rs:1452`.

Harness limit, stated rather than hidden: on the reference the main-world hook saw **no** fetch/XHR at
all (`recentRequests: []`, `wsFrames: 0`) although CDP counted 46 `/metadata` requests, and
`Network.getResponseBody` returned an empty body on both sides. The reference's rows therefore come from
the direct `/metadata` probe, and its request set (`FindManyCommandMenuItems`, `FindManyFrontComponents`,
`FindManyNavigationMenuItems`, `FindManyLogicFunctions`, `FindManyApplications`) from CDP request bodies.

Changes: `crates/front-app/src/command_menu.rs:1303` empty-state copy and `:1128` `aria-haspopup`, both
taken from the captures above. No test pinned either string; nothing was weakened.

Open tasks:

1. Command menu does not open while the routed record panel is open (port). The header button is found
   and clicked, `.command-menu-panel` never mounts and the shell keeps its 13 record rows, while the
   reference replaces the shell content. The state that decides this is not in `command_menu.rs`
   (nothing there reads a panel-open flag); it needs the shell's dock/routed-panel arbitration, which
   `app.rs` owns.
2. Deep-link shapes are not interchangeable. The port routes `/objects/people/{id}` and renders the
   panel, and separately routes `/object/:singular/:id` to the full show page
   (`crates/front-app/src/app.rs:299`, `:300`); the reference encodes the panel as
   `?panel=/object/person/{id}` and answers no panel for the port's path shape. Whichever shape is the
   product's canonical record URL has to be picked by the shell owner, then the other side follows.
3. The port's command-menu query matcher returns every Create and object-list command for any object-name
   prefix (`compan` and `peopl` both give the same 12 rows), and it mixes record results into the same
   list; the reference filters only the command catalogue in command mode and only records in search
   mode. `command_menu.rs` is the file, and the merged list is already open task 2 of the
   `Live command-menu measurement (2026-12-01)` section.
4. Page-context commands are absent on the port: the reference's default list is Collapse sidebar /
   Copy link to page / Change theme to dark / Change theme to light / Go to Probes / Show logs, and none
   of those strings exists in `command_menu.rs`.
5. Re-measure the reference's Options menu against its own menu node (not the floating-ui positioner)
   before treating `container.x` 1230 vs 1021.58 as a real anchoring delta; `menu-options` items.*
   facets are `undefined` on the reference for the same reason.
6. Isolate the reference's object-filter popup node. Both probes on that leg measured inside the
   400x900 panel, so the popup geometry pair (the port's is 200x289 at 1204,36) is still only covered by
   the 2026-12-01 command-menu capture.
7. Background isolation for the docked panel: the port marks 15 nodes inert and locks `body overflow`,
   the reference marks none and leaves the app interactive. This is the modal-vs-layout choice behind
   `panel-command-menu` deltas 6–9 and the command-menu `transform`/`width` motion difference; it belongs
   to the shell layout owner, not to `primitives.css`.
8. Three reference-only surfaces (column-header menu, Add column, Aggregate) and the port's inline
   sort/filter bars instead of floating panels — 37 of the 108 facets.
9. The port keeps 2 menu nodes mounted after dismissal (`dismiss.mounted` 2 vs 0) on both menu surfaces.
10. Reference frame timings for `menu` and `dialog` are missing because the harness never painted those
    panels; a follow-up needs the reference's own popup selectors.
11. Feed the real evaluation context instead of the placeholders in the table above
    (`command_menu.rs:170-198`): `targetObjectReadPermissions`, `targetObjectWritePermissions`,
    `objectPermissions`, `recordPermissions`, `favoriteRecordIds`, `isSelectAll`,
    `hasAnySoftDeleteFilterOnView`, `pageLayoutId`, `currentView`, and grid selection into
    `selectedRecords` / `numberOfSelectedRecords` (`:109` reads only the route). That is what keeps 95 of
    the 106 gated rows out of the port's menu.
12. `commandMenuItems` wire contract: the reference serves a plain list with no `paging`/`filter`
    arguments, an object-typed `payload` (`CommandMenuItemPayload`) and no `isSystemSideEffect` field, so
    the port's client query (`records.rs:62`) and its metadata root disagree in three places. Server-side
    work: belongs with the backend-ops-shape / metadata lanes, outside this lane's scope.
13. The port's two roots for the same entity return different sets (list 10 vs connection 113) — needs a
    dedicated probe to say which one the client should use.
14. Reference-only wire inputs for the menu: `FindManyNavigationMenuItems`, `FindManyFrontComponents` and
    `FindManyLogicFunctions` are queried by the reference client and have no counterpart in the port's
    request set; that is where its `Collapse sidebar` / `Copy link to page` / `Change theme …` catalogue
    comes from, which open task 4 lists as absent.

Gate on this lane's tip: `cargo fmt --all -- --check` clean, `cargo clippy -j 2 -p nudge-front-ui
-p nudge-front-app --all-targets` 0 warnings, `cargo test -j 2 -p nudge-front-ui` 170/0 and
`cargo test -j 2 -p nudge-front-app` 282/0. The server crates were not touched.
## Record-index column drag (2026-12-02, record-drag-drop lane)

Files: `crates/front-app/src/record_index.rs:531-1051` (drag state machine: constants
531-536, `ColumnDrag`/`PendingColumnDrag` 538-557, `highlight_slot`/`keyboard_highlight`
559-574, `destination_for_slot` 576-579, `ColumnDragState` 581-624, `layout_seams` 626-673, `slot_at` 675-683,
`keyboard_target` + announcements 685-768, `cell_box` 770-779, pointer `activate` 781-862,
`pick_up` 864-896, `step` 898-925, `drop_keyboard` 927-992, listeners 994-1051),
`record_index.rs:1053-1070` (feedback clone), `record_index.rs:1072-1113` (draggable
header cell), `record_index.rs:1193-1263` (seam layers + a11y nodes), `record_index.rs:2627-2665`
(`can_persist_view_changes`), `record_index.rs:2666-2756` (component wiring, optimistic
reorder, persist), `crates/front-app/src/records.rs:871-968` (view-field position helpers,
fractional target position, `updateViewField` call), `records.rs:1621-1736` (its unit tests),
`crates/front-app/assets/record-table.css:246-364`, `record_index.rs:4416-4483` (head DOM
assertion), `record_index.rs:4484-4566` (stylesheet geometry assertion),
`record_index.rs:4567-4595` (keyboard seam assertion).

Scope deviation: the brief listed `record_index.rs` plus the record CSS. The wire
helpers live in `records.rs` because that is where the view-field query shapes and
`metadata_mutation` already are. No server file changed: `views.rs:1451-1453` already
accepts `position` in `UpdateViewFieldInput`.

### Reference measurement

Capture: `rust/tools/capture-record-column-drag.mjs` with `PARITY_MODE=reference`,
`PARITY_SKIP_COMMIT=1`, `/objects/people`, 1440x900, the authenticated reference origin.
Artifacts: `rust/parity/record-drag/reference-2026-12-01-ref-capture.json`, `-ref2-`,
`-ref3-` (three agreeing pointer reads), `-ref4-kbd-` (the keyboard contract, with the
`-07b-`/`-07c-` multi-press steps this leg now records) and `-ref-dark-` (the same legs
seeded with `PARITY_THEME=dark`, which writes the reference `theme`/`colorScheme`
localStorage keys before navigation). Each capture has its matching PNG set. The reference
is read-only, so the drop was never committed there: 0 wire mutations and an identical
column order before and after in every run.

7 sortable handles (the label column is excluded, `visibleRecordFields.slice(1)`) and
8 seam slots, i.e. one slot per column boundary.

| measured on the reference | value |
| --- | --- |
| handle node | `div` inside the header cell, `data-dnd-sortable-handle="true"`, `role=button`, `tabindex=0`, `aria-roledescription=draggable`, `aria-pressed=false`, `aria-grabbed=false`, `aria-disabled=false`, `aria-describedby=dnd-kit-description-1` |
| handle box / cell | 149x31 inside a 150x32 cell in a 33px row |
| idle cursor | `grab` on the handle, `pointer` on the header cell, focus outline `2px solid color(display-p3 0.276 0.384 0.837)` |
| seam slot | 2x33 `div` at column-left minus 1 (470, 620, 770, 920, 1070, 1220, 1370, 1520), wrapper `position: relative; z-index: 100`, target `position: relative; transition: background-color 0.12s ease-out` |
| drop line | `::before` 2x33, `background: var(--t-color-blue)`, `border-radius: 8px` (`--t-border-radius-sm` under squircles), `left: 50%`, `opacity: 0`, `transform: translate(-50%) scaleY(0.7)`, `transition: opacity 0.12s ease-out, transform 0.12s ease-out` |
| over state | slot background `rgba(53, 102, 255, 0.34)` (dark `--t-background-transparent-blue` = `#3566ff57`), line `opacity: 1` and `scaleY(1)` |
| feedback clone | `position: fixed`, 150x33, `z-index: 2147483647`, `opacity: 0.6` (`--dnd-drag-feedback-opacity`), `cursor: grabbing`, `will-change: translate`, moved with the CSS `translate` property (`transform` stays `none`), `data-dnd-dragging="true"`, no box-shadow, no border-radius |
| source cell while dragging | keeps its own rect, `transform: none`, `opacity: 1` - it is not faded and it does not slide |
| drag cursor | `html` and `body` both compute `grabbing` with no inline style on either |
| keyboard | Space pick-up puts the clone on the source rect (621); one ArrowRight moves the clone exactly one column (621 to 771) and highlights the 770 seam; the source cell never moves; Escape returns the order and clears the clone; `aria-pressed`/`aria-grabbed` are `true` on both the source and the clone |
| live regions | `div#dnd-kit-description-1` (`display: none`, the dnd-kit instructions sentence) and two `role=status aria-live=polite` regions, each 1x1px at (-1, 899) |
| announced strings | `Picked up draggable item {recordFieldId}.` / `Draggable item {sourceId} was moved over droppable target {targetId}.` / `Dragging was cancelled. Draggable item {id} was dropped.` - the tokens are recordField UUIDs, not labels, and every sentence ends with a period |
| column model | the dragged item moves to `getDestinationIndex(dropTarget, source)`, then one `updateViewField(input: {id, update: {aggregateOperation, isVisible, position, size}})` carries the new `position`; unchanged fields are skipped by a deep-equality filter |

Source of the contract: `RecordTableHeaderDnd.tsx`, `useRecordTableHeaderDndKit.ts:67-105`,
`getDestinationIndex.ts:20`, `resolveDropFromPointer.ts:44-53`,
`useReorderVisibleRecordFields.ts:27-36`, `useSaveCurrentViewFields.ts:30-137`,
`usePerformViewEntityApiPersistOperation.ts:100-130`, `DragDropItemSortableCell.tsx`,
`DragDropItemDropTarget.tsx`, `index.css:55-64`, `viewport-zoom.css:7-15`.
### Live port capture and gate (2026-12-02)

The transport was driven against the lane build: a second `nudge-server` (`target/debug/nudge-server`,
port 3121) on a lane-private DB created by `python3 rust/tools/seed-parity-fixture.py`, querying the
lane's own people object and `name`/`jobTitle`/`createdAt` fields (ids under the `ids` key of
`chart-data-port-2026-12-02.json`; the reference ids are in the reference artifact). Sixteen cases are
recorded; the bar axis messages, the groupMode/layout defaults, the `-aggregate` key rule and the three
error identities match the stored reference capture; the remaining differences are items 7-9 above. The
reference access token expired during this pass and no mint path on `/metadata` or `/graphql` worked from
the lane (`getLoginTokenFromCredentials` returns a `LoginToken` whose field names are not guessable with
introspection disabled), so the reference leg of the table is the earlier live capture rather than a
simultaneous request - noted in the artifact.

Gate (measured on this branch): `cargo test -j 2 -p nudge-server --bins chart_` -> 11 passed, 0 failed,
1521 filtered out (7 in `chart_data.rs`, 4 registry/wording tests in `selection.rs`);
`cargo clippy -j 2 -p nudge-server --bins` -> 0 warnings; `cargo fmt --all` clean. No pixel/dashboard
rendering parity is claimed here - the client still never issues these queries (item 11).
Source of the contract: `RecordTableHeaderDnd.tsx:24-66`,
`useRecordTableHeaderDndKit.ts:67-105`, `getDestinationIndex.ts:20`,
`resolveDropFromPointer.ts:44-53`, `computeNewPositionOfDraggedRecord.ts`,
`useReorderVisibleRecordFields.ts:27-36`, `useSaveCurrentViewFields.ts:32-34,86-125`,
`useCanPersistViewChanges.ts:8-25`, `usePerformViewEntityApiPersistOperation.ts:100-130`,
`DragDropItemSortableCell.tsx`, `DragDropItemDropTarget.tsx:24-83`,
`DragDropItemDropTargetSlot.tsx:6-14`, `index.css:55-64`, `viewport-zoom.css:7-15`.

### Port measurement (light and dark)

Capture set after the last fix: `nudge-2026-12-01-port-kbd2-capture.json` (the keyboard
contract, pre-seam-anchor build, kept as the before), `nudge-2026-12-01-port-dark-capture.json`
(`PARITY_MODE=nudge PARITY_THEME=dark`) and `nudge-2026-12-01-port-final-capture.json`
(`PARITY_SKIP_COMMIT=0`, the persistence leg), each with its PNG set. Lane server on
`:3111` against a lane-private database. `nudge-2026-12-01-tip-capture.json` re-runs the same
legs against a trunk build of this section's tip, after the token restore, and reproduces every
clone/seam x in the tables below.

| aspect | reference | port | note |
| --- | --- | --- | --- |
| sortable handles / seam slots | 7 / 8 | 7 / 8 | label column excluded (`RecordTableHeaderDnd.tsx:24`) |
| slot x positions | 470, 620, 770, 920, 1070, 1220, 1370, 1520 | 471, 621, 771, 921, 1071, 1221, 1371, 1521 | constant +1 px from the desktop grid margin (`record-table.css:155`) |
| pointer over at x=1091/1092 | highlights the 1070 slot | highlights the 1071 slot | `resolveDropFromPointer` midpoint rule, `record_index.rs:675-683` (`slot_at`), seams anchored at `record_index.rs:626-673` |
| feedback clone | 150x33, `position: fixed`, `z-index: 2147483647`, `opacity: 0.6`, `cursor: grabbing`, `transform: none` (moved with `translate`) | 150x33, same, x +1 | `cell_box` copies the head-row height, not the inner cell (`record_index.rs:770-779`, `record_index.rs:1053-1070`) |
| source cell while dragging | `transform: none`, `opacity: 1` | same | the port never fades or slides the source |
| drag cursor | `html`/`body` compute `grabbing`, no inline style | same via `body.record-column-dragging` + `html:has(> body.record-column-dragging)` (`record-table.css:260-266`) | |
| grab handle box | 149x31 inside a 150x32 cell (`div.s15hjodz`) | 149x32 inside a 150x32 cell (`.record-header-title`) | 1 px handle height unexplained by the capture; same `cursor: grab`, same `user-select: none`, same focus outline |
| over colour | slot `rgba(53, 102, 255, 0.34)`, line `color(display-p3 0.276 0.384 0.837)`, `matrix(1, 0, 0, 1, -1, 0)` | identical strings in light and dark | `record-table.css:307-337` |
| `aria-grabbed=true` handles during a keyboard drag | 2 (source + clone) | 2 | |
| live sentences | `Picked up draggable item {id}.`, `Draggable item {a} was moved over droppable target {b}.`, `Dragging was cancelled. Draggable item {id} was dropped.` | byte-identical templates | the `{id}` tokens are each side's own recordField UUIDs |
| Escape / cancel | clone removed, cursor back to `auto`, order unchanged, 0 mutations | same | |

### Keyboard contract as measured

The reference overlay translates exactly one column width (150 px) per arrow press and
excludes the active item's own cell from the droppable set, so a net move one column to the
right takes two presses. Measured on `-ref4-kbd` (clone x / highlighted seam x):

| step | reference clone x | reference seam | port clone x | port seam |
| --- | --- | --- | --- | --- |
| Space pick-up | 621 | none | 622 | none |
| ArrowRight #1 | 771 | 770 | 772 | 771 |
| ArrowRight #2 | 921 | 920 | 922 | 921 |
| ArrowLeft x2 | 621 | 770 | 622 | 771 |
| ArrowRight #1 again | 771 | 770 | 772 | 771 |
| Escape | removed | none | removed | none |

The two non-obvious rows are the pickup (no seam is highlighted while the overlay sits on its
own cell) and the round trip back to the source (the seam lands on the *right* edge of the
source, slot `index`, not the left edge). Both are implemented by `keyboard_highlight`
(`record_index.rs:568-574`) feeding `highlight_slot` (`record_index.rs:559-566`), with
`pick_up` starting with `seam: None` (`record_index.rs:864-896`), and are pinned by
`the_keyboard_drag_highlights_the_seam_the_reference_measures` (`record_index.rs:4567-4595`).
The commit destination still comes from `destination_for_slot` (`record_index.rs:576-579`),
which is the reference `getDestinationIndex` shape, so a single ArrowRight stays a no-op on
both sides rather than being silently rounded.

### Persistence and the permission gate

`rust/parity/record-drag/permission-shape-2026-12-02.txt` holds both sides of the gate probe
(no credentials in it). The reference role answers `permissionFlags` with 15 entries
(AI_SETTINGS ... WORKSPACE_MEMBERS) and **no `VIEWS`**, and every TABLE view is
`visibility=WORKSPACE`, `createdByUserWorkspaceId=null`; `useCanPersistViewChanges.ts:16-22`
therefore returns false and `useSaveCurrentViewFields.ts:32-34` returns before the mutation.
That is why no reference drop was ever committed live: the read-only rule and the seeded
permission agree. The lane fixture role does carry `VIEWS` (the port answers 16 flags, the same
15 plus `VIEWS`), so the commit path was measured on the port only:

- `nudge-2026-12-01-port-final-capture.json`: the pointer drop sends one
  `mutation UpdateViewField` over `/metadata` with
  `{"input":{"id":"93b54ad6-4321-5e80-be87-8b9cd7c29dc4","update":{"position":5.5}}}`; the
  keyboard drop (two ArrowRight then Space) sends one more for a different field at
  `5.25`. One mutation per drop, matching `useReorderVisibleRecordFields.ts:34-36` - the
  capture's `keyboard-drop` list is cumulative. `orderAfterReload` equals `orderAfter`, so the
  reorder survives a reload.
- `nudge-2026-12-01-port-no-views-capture.json`: with `VIEWS` removed from the fixture role the
  drag still works but 0 mutations go out and `orderAfterReload` equals `orderBefore` - the
  optimistic reorder reverts, which is the reference's `canPersistChanges: false` behaviour.
- `nudge-2026-12-01-port-committed-capture.json` is the earlier build for the same leg and it
  sent `position: 8.0`; the fractional midpoint math ported from
  `computeNewPositionOfDraggedRecord.ts` (`records.rs:896-953`) is what changed.

### Motion tokens

The seam uses the reference's literal `120ms ease-out` for both the slot background and the
line (`DragDropItemDropTarget.tsx:22,39-43`, mirrored at `record-table.css:311,326`); the
header cell keeps `transition: background 0.1s ease`, which is what the reference computes on
its cell wrapper (`record-table.css:276-278`, chain node `div.s5e6ds0` 150x33 in
`reference-2026-12-01-ref4-kbd-capture.json` against the port's `span.record-header-cell`
150x32). No new
easing curve was introduced and no duration token from the animation-tokens lane was reused,
because the reference drag CSS does not use one. `[data-dnd-dragging='true']` carries the
`opacity: 0.6` feedback token plus the zoom inversion (`record-table.css:246-258`,
`viewport-zoom.css:7-15`); the `--dnd-drag-source-opacity: 0.3` token declared next to it
(`record-table.css:249`, mirrored from `index.css:55-58`) is intentionally unused by this
surface - the reference gates the source fade on `$isDragSourceFaded`
(`DragDropItemSortableCell.tsx:48`) and the header dnd never passes it, which is why the
measured source cell keeps `opacity: 1`. The consumers of that token are the surfaces still
unported (kanban card `RecordCard.tsx:15`, row `RecordTableDraggableTr.tsx:57`, list row
`RecordListDraggableRow.tsx:19`), so the declaration stays for them rather than being invented
per lane.

### Open tasks for this surface

- Row drag-and-drop reorder exists in the reference and is not ported:
  `record-table-row/components/RecordTableRowSortable.tsx:47-76`,
  `record-table-row/components/RecordTableDraggableTr.tsx:42-85`,
  `object-record/record-drag/hooks/useProcessRecordWithoutGroupDrop.ts:40-63`,
  `record-table-cell/components/RecordTableCellDragAndDrop.tsx`. Not invented here; needs its
  own lane plus the row position column the drop handler writes.
- Column resize is not ported: `record-index/components/RecordColumnResizeHandle.tsx:5-32`,
  `record-table-header/hooks/useResizeTableHeader.ts`,
  `states/isRecordTableColumnResizableComponentState.ts`. Consequence in
  the drag: the reference's served stylesheet hides the handle inside the clone with
  `[data-dnd-dragging] .s9e6t59 { display: none }` (a linaria hash, present in the
  `cssRules` array of `reference-2026-12-01-ref4-kbd-capture.json`, not a source line); the
  port clone has no handle to hide, so that rule has no counterpart.
- Widget/read-only header context is not ported. The reference disables the sortable handle
  through `isRecordTableColumnHeadersReadOnlyComponentState` (default false,
  `isRecordTableColumnHeadersReadOnlyComponentState.ts:4-9`) which
  `RecordTableWidgetStatesEffect.tsx:25-31,69-74` sets only inside a widget, and swaps the
  add-column button for an empty column (`RecordTableHeaderDnd.tsx:60-64`). The port has no
  widget host, so the handle is always enabled - which is the reference behaviour on the
  records page.
- The touch activation constraint is not ported. The reference switches by pointer type
  (`getDragActivationConstraints.ts:15-25`): touch waits 250 ms with a 5 px tolerance (`:5-6`)
  so a scroll gesture never becomes a drag, while mouse/pen only needs the 8 px distance
  (`:10`). The port listens for pointer events without checking `pointerType`
  (`record_index.rs:1098`, `record_index.rs:996-1027`) and applies the 8 px distance to every
  pointer (`record_index.rs:531`), so a touch swipe past 8 px on a header handle starts a
  column drag where the reference keeps scrolling.
- Drop-slot layout at idle: the reference slots are in the head flex row already at rest
  (`DragDropItemDropTargetSlot.tsx:6-14`, measured 470...1520 with no drag in progress); the
  port positions its overlay slots in `layout_seams` on the first drag event, so an idle probe
  reports all 8 slots at the layer origin (8 x 222). Visually identical (the lines are
  `opacity: 0` until drag-over), but any future selector-based assertion must run a drag first.
- Portal placement: while dragging the reference has three fixed body-level layers (one `0x0`
  `z-index: 10002` a11y container and the two `1x1` live regions); the port renders the clone
  and both a11y nodes inside the table DOM, so the same probe returns 0.
- `updateViewField` payload keys: the drag commit sends `{ id, update: { position } }`
  (`records.rs:955-968`) while the reference sends
  `{ id, update: { aggregateOperation, isVisible, position, size } }`
  (`useSaveCurrentViewFields.ts:115-121`, golden variables in
  `rust/parity/reference/view-plane-actions.json` under `actions/toggleColumn`). The port
  server merges the nested object over the flat input (`server/src/metadata/api/views.rs:1056`)
  so the omitted keys stay unchanged - wire shape differs, effect does not.
- Multi-root GraphQL queries: the port rejects `{ currentUser { ... } getViews { ... } }`
  with `Operation "query" has more than one root field.`
  (`server/src/metadata/api/graphql.rs:196`); the reference accepts it. Same probe, both
  sides, in `permission-shape-2026-12-02.txt`. Out of this lane's file scope.
- The drop-confirmed sentence is the only announced string without a two-sided capture: the
  reference legs all ran with `PARITY_SKIP_COMMIT=1`, so a keyboard drop was never exercised
  there (the read-only rule), and the port's `announce_dropped`
  (`record_index.rs:708-714`) carries dnd-kit's default wording. The three reference-measured
  templates (pickup, moved-over, cancelled) do match byte for byte.
- The remaining sub-pixel-class differences are all 1 px: the +1 seam/clone x inherited from
  the desktop grid margin (`record-table.css:155`) and the 1 px shorter reference handle
  (149x31 vs 149x32). Every other value in the tables above matched the measured strings
  exactly.

Gate on this lane's tip: `cargo fmt --all --check` clean, `cargo clippy -j 2 -p nudge-front-app
--all-targets` 0 warnings, `cargo test -j 2 -p nudge-front-app` 293/0.


## Dashboard edit-mode surface (2026-12-02, dashboard-edit-mode lane)

Frontend items 6 and 7 of the dashboards-plane section above. Item 6 landed on main
before this lane started; item 7 (picker, drag affordance, resize handles, tab bar,
remove action) is the work below, plus two client defects that the item-7 measurement
exposed on the save path.

### Reference authority, and why the reference leg is source rather than pixels

A live reference dashboard cannot be captured from the read-only workspace, and the
blocker is measured rather than assumed (`parity/dashboards/edit-reference-refdiag-refdiag.json`,
`routes-reference-recordpage-diag.json`). `getPageLayouts` returns exactly two rows, both
bound to the `Probes` custom object (`objectMetadataId: bbf1f80d-8042-4328-a986-8454ac75f6ee`):
`044284c2-2604-45e2-a433-7e9b291f1ca7` type `RECORD_PAGE` "Default Probe Layout" with five
`VERTICAL_LIST` tabs (Home, Timeline, Tasks, Notes, Files), and `fd29b588-194b-4e2a-a5bf-eb4ec6590008`
type `RECORD_FORM` "Creation Form" with one tab (Fields). There is no `DASHBOARD` layout,
no dashboard record and no dashboard query root - `getDashboards`, `dashboards` and
`findManyDashboards` each answer `Cannot query field` - the `Probes` grid renders
`All Probes · 0`, `getPageLayouts` accepts no `filter` argument, and
`__schema.queryFields` is rejected, so the surface cannot be enumerated further. Probing
the nearest live page-layout surface (a company record page, which is authenticated
through the tool's form-login path - cookie/token seeding answers `/welcome`) returns an
empty strip: `[role=tab]`, `[data-testid^="tab-"]` and `.page-layout-tab-list` are all
absent, because Company has no bound `RECORD_PAGE` layout in this workspace. Item 7 is
therefore pinned against the upstream source, which is readable locally, and every claim
below carries its file:line:

- `ui/layout/tab-list/constants/TabListGap.ts:1` `TAB_LIST_GAP = 4`
- `ui/layout/tab-list/constants/TabListHeight.ts` `TAB_LIST_HEIGHT = themeCssVariables.spacing[10]`
- `ui/layout/tab-list/constants/TabListPadding.ts` `TAB_LIST_HORIZONTAL_PADDING = 8`
- `ui/layout/tab-list/constants/TabListRowHeightCssVariable.ts` `'--tab-list-row-height'`
- `page-layout/constants/PageLayoutRecordIdentifierBarHeight.ts` `= 40`
- `page-layout/components/PageLayoutTabList.tsx:65-97` (container, hairline), `:358`
  (the strip returns null only for zero tabs), `:477-502` (`direct` vs `dropdown` add-tab)
- `ui/layout/tab-list/components/TabListRow.tsx:3-11,26-33` (`gap`, `overflow-x`,
  `Tabs.List` plus `Tabs.Indicator`)
- `twenty-ui/src/primitives/navigation/internal/tab/Tab.module.scss:13-41` `.list`,
  `:43-111` `.tab`, `:113-124` `.content`, `:163-187` `.indicator`
- `page-layout/components/PageLayoutGridResizeHandle.tsx:22-163` (all eight axes:
  corner wrappers `spacing[4]` = 16px with `nwse`/`nesw-resize`, side wrappers padding
  `spacing[2]`, bars `spacing[5]` long and `icon.stroke.lg` thick, `row-resize`/`col-resize`,
  insets `spacing[1.5]`, corner icons transparent until hover)
- `page-layout/widgets/widget-card/components/WidgetCard.tsx:62-112` (1px border when
  editable, `border.radius.md`, hover border `border.color.strong`)
- `side-panel/pages/page-layout/components/SidePanelPageLayoutDashboardWidgetTypeSelect.tsx:283-383`
  (picker groups: Charts, Views, Other, Front Components)

Every token and geometry above already matched the port. Five rules were missing and were
added:

- `crates/front-app/assets/dashboard.css:265` `min-inline-size: 0` on
  `.page-layout-tab-list` (`Tab.module.scss:16`), `:311` the same on
  `.page-layout-tab-content` (`Tab.module.scss:119`)
- `dashboard.css:290` `cursor: pointer` and `:297` `min-block-size: 0` on
  `.page-layout-tab` (`Tab.module.scss:55,64`)
- `crates/front-app/src/dashboard.rs:1777` `data-testid="tab-{id}"` on each tab, from
  `TabListItem.tsx:14,53` (`TAB_TEST_ID_PREFIX = 'tab-'`)
- `crates/front-app/src/dashboard.rs:1996` the strip's visibility condition changed from
  `tab_count.get() > 1 || editing.get()` to `tab_count.get() > 0`, because the reference
  hides the strip only when there are no tabs (`PageLayoutTabList.tsx:358`). Measured
  before on the captured one-tab dashboard: `tabs: 0` in view mode - no chip, no 40px band,
  no hairline, and no way to re-select a tab after switching
  (`edit-nudge-diag-diag3.json`). After: `Tab 1` renders in view mode in both themes and
  the `New Tab` control stays edit-only, pinned by the flipped assertion in
  `view_mode_hides_the_editing_affordances` (`dashboard.rs:3507-3550`); the strip is
  asserted present and `.page-layout-tab-new` absent.

### Two save-path defects, both measured before and after

1. `dashboard.rs:1198-1221` - the save chain ran inside `spawn_scoped`, which is bound to
   the reactive owner that built it, so a click-initiated request was cancelled before it
   reached the wire. Measured: the header stayed in edit mode with nothing saved
   (`after-save-dom: "360 | true | Save|Cancel"`, zero mutation legs in the request log,
   `edit-nudge-populated-save-save.json`). Now dispatched through the crate's own idiom
   for click-driven network (`crate::app::spawn_detached`, the pattern at
   `file_field.rs:733`) with `spawn_scoped` kept for the host test build behind the same cfg pair.
2. `dashboard.rs:1358-1366` - `operation_name` returned the whole second whitespace token,
   so the body carried `operationName: "UpdatePageLayoutWidget($id:"` and the server
   answered `Unknown operation named "UpdatePageLayoutWidget($id:"`
   (`GRAPHQL_VALIDATION_FAILED`). Measured in `edit-nudge-populated-save-savefix.json`:
   with defect 1 fixed the mutations do reach the wire and the app renders
   `Could not save the dashboard layout.`. After the parse fix the same leg carries
   `operationName: UpdatePageLayoutWidget`, leaves edit mode cleanly
   (`after-save-dom: "0 |  | Edit | "`) and persists the cell
   (`edit-nudge-populated-save-committed.json`). `the_mutation_documents_name_their_own_operation`
   (`dashboard.rs:3378-3390`) pins the derived name for all six mutation documents; no
   existing assertion was relaxed, and the reload leg below is recorded as an open task
   rather than papered over.

### Port measurements on the final build (both themes)

`parity/dashboards/edit-nudge-final-final.json` (light) and
`edit-nudge-final-finaldark.json` (dark), repro with `routes-final.json`:

- tab list: `h 40`, `gap 4px`, `padding-left 8px`, `--tab-list-row-height: 40px`,
  `user-select: none`, `min-inline-size: 0px`, `::after` `1px` at
  `border.color.light` (`0.945` light / `0.114` dark)
- tab: `data-testid="tab-7a7a…011"`, `48x40`, `cursor: pointer`,
  `min-block-size: 40px`, `13px/500`, `aria-selected="true"`, `data-active`,
  content `padding-block 4px`, `padding-inline 8px`, `gap 4px`, radius `16px`
  (the squircle-doubled `border.radius.md`, `front-ui/src/components/theme.rs:8-15`)
- active underline: `1px`, `border.color.inverted` (`0.2` light / `0.922` dark),
  width `48px` = tab width, `z-index 1`
- `New Tab` (edit mode only): `40px` tall, `margin-left: 4px`, `13px`, label `New Tab`
- grip: `20x20`, `cursor: grab`, 14px icon, `data-state="expanded"`
- resize handles: `n`/`s` `36x19` `row-resize`, `e`/`w` `19x36` `col-resize`,
  four corners `16x16` with `nwse`/`nesw-resize`, insets `spacing[1.5]` - matching
  `PageLayoutGridResizeHandle.tsx:22-163`
- remove: `24x24`, `opacity 1`, `aria-label="Remove widget"`; idle: `data-visible`
  removed, `opacity 0`, width `0`, handles `display: none`
- card: `1px` border, radius `16px`, background flips with the theme, no shadow

Only colours differ between the two themes; every geometry value is identical. The
drag/resize/picker/tab legs re-run on this build reproduce the earlier numbers exactly
(`after-drag "5 | 4 | span 6 | span 6"`, `during-drag "… react-draggable-dragging | 5 | 4 |
true | 0"`, `after-resize "4 | 19 | span 4 | span 5 | false"`, `picked-count 9`,
`tab-titles "Tab 1|Untitled|New Tab"`, `cancel-restores "7 | 1 | 0 | 8 |  | Edit"` -
compare `edit-nudge-populated-edit-{editlight,editdark}.json` with the retained
`routes-nudge5.json`), and the empty-state placeholder legs are unchanged
(`routes-parallax.json`, item 6).

### Structural deviations kept

- Active underline: the port paints `.page-layout-tab[data-active]::after`
  (`dashboard.css:329-338`); the reference renders a separate `Tabs.Indicator` element
  sized by `--active-tab-width`/`--active-tab-left` (`Tab.module.scss:163-187`,
  `TabListRow.tsx:31`). Same colour, same 1px, same width, and neither side declares a
  transition, so there is no motion difference to measure.
- Handle hit area: the port keeps `.widget-card-resize-handle` at
  `display: none` until the grid item is hovered (`dashboard.css:464-472`), while the
  reference always lays the wrappers out and hides only the icon
  (`PageLayoutGridResizeHandle.tsx:26-27`). With a mouse the two are equivalent; on touch
  the port has no handle to press. Not changed, because no touch capture exists on either
  side.
- Picker groups: the port renders Charts (5) + Other (2) = 7 items, matching
  `GRAPH_TYPE_OPTIONS` plus the iFrame/Rich Text rows; the reference's Views and Front
  Components groups come from record-table views and `FIND_MANY_FRONT_COMPONENTS`
  (`SidePanelPageLayoutDashboardWidgetTypeSelect.tsx:107-133,283-383`), which the port has
  no surface for yet (open task 5).
- Save transport: the port sends one mutation per layout diff
  (`run_layout_ops`, `dashboard.rs:1261-1356`); the reference sends a single bulk
  `updatePageLayoutWithTabsAndWidgets` (`useSavePageLayout.ts:55-96`,
  `convertPageLayoutDraftToUpdateInput.ts:38-87`). Blocked server-side (open task 3).
- `data-disabled`, `data-variant="filled"` and the compact tab size have no port rules;
  the port never renders a disabled or filled tab (`dashboard.rs:1773-1783`).

### Gate

`cargo fmt --all --check` clean, `cargo clippy -j 2 -p nudge-front-app --all-targets` 0
warnings, `cargo test -j 2 -p nudge-front-app --bins` 308/0, `tools/build-frontend.sh`
re-hashed to `dashboard-f883fc17689e739f.css` with the new rules confirmed in `dist/` and
re-measured through the browser. The clippy leg required one honest fix:
`move_interaction`/`end_interaction` (`dashboard.rs:1037,1048`) are reachable only from the
wasm-only `bind_grid_listeners` (`dashboard.rs:2039`) and from host tests, so the host
bin build reported them as dead code. Both now carry
`#[cfg(any(target_arch = "wasm32", test))]` - the same cfg-on-the-item idiom as
`record_empty_state.rs:267`. The warning is reproducible at this lane's previous tip
(`bc9e3cdf`) with the same command.

### Open tasks

1. A drag does not survive a reload, server-side. `apply_widget_update`
   (`crates/server/src/metadata/api/page_layouts.rs:931-935,956-961`) writes `position` but
   never derives `"gridPosition"`, while the create path does (`grid_position_of` at
   `:667`, inserted at `:680`) and both the read projection and the ordering key use it
   (`:47`, `:412-414`). Measured: after a successful save the DB row carries the new
   `position` and the stale `gridPosition`, and the reloaded grid renders the old cell
   (`reloaded: "8 | f821fcc5-1caa-5e52-978e-fdc02105d7d7 | 7 | 1"` in
   `edit-nudge-populated-save-committed.json`). Landing point: bind
   `grid_position_of(position.as_ref())` and add `"gridPosition" = $12` to that UPDATE.
2. `PageLayoutWidgetPosition` is an empty union
   (`crates/server/src/metadata/api/selection.rs:691-694`), so the port cannot use the
   reference's read order (`position.__typename === 'PageLayoutWidgetGridPosition'` first,
   legacy `gridPosition` as fallback, `page-layout/utils/getWidgetGridPosition.ts:3-6`); the
   port's query selects only `gridPosition` (`dashboard.rs:41`, parsed at `:1439`).
3. Bulk save is unreachable for new rows: `update_page_layout_with_tabs_and_widgets`
   requires UUID ids for every tab and widget
   (`crates/server/src/metadata/api/page_layouts.rs:1065,1108`), which is why the port saves
   per operation instead of in the reference's single request.
4. View-mode tabs do not own the URL. The reference navigates to `#<tabId>` when the
   surface owns the route and the layout is not being edited
   (`PageLayoutTabList.tsx:193-217`), so a tab survives a reload and a deep link; the port
   only sets signals (`select_tab`, `dashboard.rs:918-925`).
5. Picker groups Views and Front Components are absent, pending the record-table view
   widgets and the `frontComponents` query root
   (`SidePanelPageLayoutDashboardWidgetTypeSelect.tsx:107-133,123-133,283-383`); the port's
   picker is the direct-create variant (`dashboard.rs:1789-1802`) where the reference
   supports both `direct` and `dropdown` (`PageLayoutTabList.tsx:477-502`).
6. Overflow tabs: the reference measures the row and moves the rest into a `More`
   dropdown, reorderable by drag (`PageLayoutTabList.tsx:154-167,444-475`,
   `useTabListMeasurements`); the port renders every tab with no measurement and no
   overflow control (`dashboard.rs:1763-1804`).
7. Keyboard model: `Tabs.List` sets `activateOnFocus={false}` and roves focus with the
   arrow keys (`TabListRow.tsx:26-33`, `TabsList.tsx:14-24`, `focusNextEnabledTab.ts`); the
   port's tabs are plain buttons inside a `role="tablist"` div.
8. react-grid-layout compaction and collision are not modelled, so two widgets can share
   cells and an overlapped card loses its handle hit area (deviation 2 above); the
   reference also places the drop preview through `cssTransforms`, and the port maps the
   pointer onto grid lines directly.
9. Chart default field selection still comes from the port's own projection
   (`crates/front-core/src/projection.rs:7-32`), where the reference builds it from the
   opportunity fields (`useOpportunityDefaultChartConfig`, used at
   `SidePanelPageLayoutDashboardWidgetTypeSelect.tsx:159`).
10. The widget/tab settings side-panel pages (rename, colour, filters, layout mode) are
    outside this lane's files and are not ported
    (`side-panel/pages/page-layout/components/{SidePanelPageLayoutWidgetSettings,SidePanelPageLayoutTabSettings,ChartSettings,ChartFiltersSettings}.tsx`).

### Task 1-4 outcomes (2026-12-02, dashboard-open-tasks lane)

Commits: `9141bcec` read order, `74172c6f`+`f0ce25a8` bulk reconciliation + union
registration, `0f9cbc96` contract probe + captures, `9b6c00eb` tab route ownership,
`785e5ea0` discriminator module move. Proving capture:
`parity/dashboards/edit-nudge-tab-url-taburl4-2026-12-02.json` (+ `.png`), steps in
`parity/dashboards/routes-tab-url-port-2026-12-02.json`, live server `:3010`, lane DB
`nudge_dash_route_cap`, viewport 1440x900, theme light.

1. CLOSED, differently from the landing point written above. `apply_widget_update`
   (`crates/server/src/metadata/api/page_layouts.rs:906-963`) still writes `position` only,
   and that is the reference shape: `gridPosition` is `WasRemovedInUpgrade`, derived at create
   (`grid_position_of` bound in `insert_layout_widget`, `:1081`) and never rewritten by the
   update path. The drag now survives the reload because the reader stopped depending on the
   stale column (task 2). Measured: probe `03-after-drag` moves widget
   `f821fcc5-1caa-5e52-978e-fdc02105d7d7` from cell `1/7` to `5/7`, `05-after-save` still
   shows `1/7` in the pre-refetch DOM, and `06-reloaded-new-tab` renders `5/7` again after a
   full reload. DB after the save:
   `position = {"row":4,"column":6,"rowSpan":6,"columnSpan":6,"layoutMode":"GRID"}` while
   `gridPosition` keeps the legacy `{"row":0,"column":6,...}` - the row CSS vars are
   `--widget-row-start: 5` from `position`, so the port reads the canonical column.
2. CLOSED. `PageLayoutWidgetPosition` is registered as a union with the three reference
   members (`crates/server/src/metadata/api/selection.rs:691-695`, captured in
   `parity/dashboards/reference-layouts-2026-12-02.json`), the widget projection answers
   `position.__typename` (`crates/server/src/metadata/api/page_layout_position.rs:3-21`,
   called at `crates/server/src/metadata/api/service.rs:1681`), and the client query selects
   both shapes (`dashboard.rs:44`) and reads position-first
   (`geometry_of`, `dashboard.rs:1511`). Wire + rows side:
   `parity/dashboards/position-contract-reference-2026-12-02.json` vs
   `position-contract-nudge-before-2026-12-02.json`
   (`rust/tools/probe-widget-position-contract.py`).
3. SERVER HALF CLOSED, CLIENT HALF OPEN. The bulk root now reconciles draft rows (tab/widget
   insert, hard-delete vs deactivate) and orders widgets from `position`; pinned by the DB
   test `bulk_page_layout_save_reconciles_draft_rows_and_orders_by_position`
   (`crates/server/src/metadata/api/roles.rs`). Still open: `save()`
   (`dashboard.rs:1246`) issues one mutation per operation through `run_layout_ops`
   (`dashboard.rs:1334`) instead of the reference's single
   `updatePageLayoutWithTabsAndWidgets` request, because the client draft ids are
   `draft-tab-N`/`draft-widget-N` strings and `require_uuid` (`page_layouts.rs:189`) rejects
   them; the port maps draft→server ids after each response (`dashboard.rs:1415-1423`) and
   re-pins the route hash through that map (`dashboard.rs:1277-1281`). Needs uuidv4 draft ids
   client-side plus a deterministic host path.
4. CLOSED. View-mode tabs now own the URL exactly as the reference does: `select_tab`
   (`dashboard.rs:952-961`) writes `#<tabId>` and returns early while `editing` is true
   (`PageLayoutTabList.tsx:193-217`), `follow_route` (`dashboard.rs:976-997`) gives the hash
   precedence over the initial tab and ignores an unknown id
   (`PageLayoutTabListEffect.tsx:50-55`), `route_tab_id` reproduces `parseTabRouteHash`
   (`dashboard.rs:773`), `add_tab` puts the new tab into the URL
   (`dashboard.rs:999`, `usePageLayoutAddTabStrategy.onCreate`), `cancel` re-pins a stale
   hash with `replace: true` (`dashboard.rs:915-950`,
   `PageLayoutTabListEffect.tsx:70-93`), and the sink is wired to
   `use_navigate`/`use_location` at `dashboard.rs:2168-2185`. Measured: `01-loaded` hash
   `""` → `04-draft-tab-added` hash `#draft-tab-1` → `05-after-save` hash
   `#c79bfe7e-6e1c-48a5-9552-561ad022390f` → `06-reloaded-new-tab` keeps `Untitled:true` →
   `07-view-tab-clicked` (tab 1) hash `#7a7a0000-0000-4000-8000-000000000011` → `08` reload
   keeps `Tab 1:true`. Host tests: `the_route_hash_keeps_only_the_tab_segment`,
   `a_view_mode_tab_click_writes_the_tab_into_the_url`,
   `a_route_hash_selects_the_tab_the_layout_arrives_under`,
   `a_route_hash_absent_from_the_layout_falls_back_to_the_grid_tab`,
   `cancelling_replaces_the_hash_of_a_discarded_tab` (`dashboard.rs:3762+`).
   Reference leg is source-based, not a live capture: the reference workspace has no
   dashboard rows (`parity/dashboards/edit-reference-ref-dash-list-reftabs-2026-12-02.json`,
   body text "Add your first Dashboard", `0` rows) and this lane may not provision them.

Merge hazard for the batch: the server half lives in three files whose hunks are inseparable
(`api.rs` mod list, `service.rs` import + call site, `page_layout_position.rs`). The earlier
merged TEST-target failure came from resolving `service.rs` toward main (function and call
site dropped, `db_tests` assertion kept) - `git merge-tree --write-tree origin/main HEAD`
now reports a clean tree, and the pin no longer lives behind CI's `--skip ::db_tests::`
filter (`.github/workflows/ci.yml:30`). Note `cargo test -p nudge-server --lib` is not a
valid leg at all: the crate declares only `[[bin]]` (`crates/server/Cargo.toml:9-11`), so the
command errors `no library targets found in package 'nudge-server'`; use `--bins`.

### Task 3 closed, task 4 corrected (2026-12-02, dashboard-open-tasks lane)

Commits: `22781590` (single bulk request + uuid drafts), `63813f30` (view body follows the
selected tab). Proving capture:
`parity/dashboards/edit-nudge-bulk-save-bulksave4-2026-12-02.json` (+ `.png`,
`edit-nudge-bulk-save-reloaded-bulksave4-2026-12-02.png`), steps in
`parity/dashboards/routes-bulk-save-port-2026-12-02.json`, live server `:3010`, lane DB
`nudge_dash_route_cap`, viewport 1440x900, theme light.
`edit-nudge-bulk-save-bulksave2-2026-12-02.json` is kept as the pre-`63813f30` capture that
shows the body mismatch described under task 4.

3. CLOSED. `save()` (`dashboard.rs:1124`) now issues the reference's single request.
   - Draft rows carry uuids: `browser_uuid` (`dashboard.rs:467`) is
     `crypto.randomUUID()` (web-sys `Crypto` feature added at
     `crates/front-app/Cargo.toml:27`), `draft_uuid` (`dashboard.rs:480`) falls back to
     `DRAFT_UUID_PREFIX` (`dashboard.rs:78`) plus the counter so host tests stay
     deterministic, and `next_id` (`dashboard.rs:750`) no longer prefixes a kind.
   - The six per-operation mutation constants and `LayoutOp` / `diff_layout_ops` /
     `resolve_draft_ids` / `run_layout_ops` are deleted (-171 lines).
     `bulk_layout_input` (`dashboard.rs:1211`) emits
     `{name, type, tabs: [{id, title, position, layoutMode, widgets: []}]}` with
     `widget_input_body` (`dashboard.rs:590`) starting from the draft's own widget id, and
     `run_bulk_save` (`dashboard.rs:1235`) requires the echoed layout id.
   - Measured in `bulksave4`: `request ops` over the whole session contains exactly
     `UpdatePageLayoutWithTabsAndWidgets: 1` and no
     `createPageLayoutTab`/`createPageLayoutWidget`/`updatePageLayoutWidget`/`destroy*`
     root. The payload's `input.tabs` = the existing `7a7a…011` tab (8 widgets, ids
     unchanged) + the new `7de9fa8d-bc24-4c4c-ade6-969c1b3c6c3a` "Untitled" at position 1
     holding the new `1140c39a-d53f-4915-8674-1d09e5b3bd00` `STANDALONE_RICH_TEXT` at
     `{"row":0,"column":0,"rowSpan":4,"columnSpan":4,"layoutMode":"GRID"}`. Same ids in the
     DB after the request (`core."pageLayoutTab"`, `core."pageLayoutWidget"`), same ids in
     probes `05-picked` → `06-saved` → `07-after-reload`, so nothing remaps ids any more.
   - Host tests: `the_bulk_input_carries_the_whole_desired_layout` (`dashboard.rs:2993`),
     `an_emptied_tab_is_submitted_without_the_widget_it_lost` (`:3042`),
     `a_draft_id_is_a_uuid_the_bulk_root_accepts` (`:3328`),
     `the_draft_ids_are_the_ids_the_saved_layout_keeps` (`:3344`),
     `the_bulk_save_documents_its_own_operation` (`:3389`); the two drag tests now assert
     `draft_layout`/`is_dirty` (`dashboard.rs:1116-1122`).
     `cargo test -j 2 -p nudge-front-app dashboard::` 47/0.

4. CORRECTED - the closure above was partial. Its own artifact shows the defect: in
   `edit-nudge-tab-url-taburl4-2026-12-02.json`, `05-after-save` and `06-reloaded-new-tab`
   keep `Untitled:true` in the strip while the cards list is Tab 1's eight widgets. The
   view-mode body read only `viewed_tab`, which `sync`/`cancel`/`save` clear, and
   `render_dashboard` then falls back to the first grid tab that has widgets
   (`dashboard.rs:2166-2174`). `63813f30`: `view_tab_id` (`dashboard.rs:642`) falls back to
   the selected tab and `DashboardSurface` renders the live tab list rather than the fetched
   snapshot (`dashboard.rs:1900-1911`). Measured in `bulksave4`: `06-saved` cards
   `["1140c39a-…"]` and `07-after-reload` cards `["1140c39a-…:1/1"]`, both under hash
   `#7de9fa8d-…`, i.e. strip, body and URL agree in-session and after a reload. Host test
   `the_view_body_renders_the_tab_the_url_names` (`dashboard.rs:3695`). The reference leg
   stays source-based (`PageLayoutTabList.tsx:193-217`,
   `usePageLayoutAddTabStrategy.ts:42-60`): the reference workspace has no dashboard rows and
   this lane may not provision them.

Tooling: `tools/capture-dashboard-edit.mjs:21` adds `PARITY_POST_DATA_LIMIT` (default `3000`,
so existing captures are byte-identical); the proving run used `20000` to record the whole
bulk payload at `:225`.

### Task 7 closed: roving tab focus (2026-12-02, dashboard-open-tasks lane)

Commit `8f8ec393`. The recorded gap was accurate: the port's tabs were plain buttons inside a
`role="tablist"` div, so every tab joined the Tab sequence and no arrow key did anything.

Reference contract, source-derived. `TabListRow.tsx:41-49` renders the strip as
`Tabs.List activateOnFocus={false}` plus `Tabs.Indicator`; `TabsList.tsx:10-41` defaults
`loopFocus` to true. Twenty's own `focusNextEnabledTab.ts` bails on alt/ctrl/meta/shift
(`:29`), collects `[role=tab]` scoped to the event's list (`:35-41`), and returns without
acting when the candidate is available (`:82`) so Base UI handles the move. Base UI 1.9.0 then
owns the rest: `useCompositeItem.mjs:21` emits `tabIndex: isHighlighted ? 0 : -1` — the single
stop follows the *highlighted* item, not the selected one; `useCompositeRoot.mjs` handles the
keydown (arrow/Home/End keys, `enableHomeAndEndKeys: true`, aborts when any modifier is set
because `modifierKeys = EMPTY_ARRAY`, Home/End → min/max enabled index, wraps at the bounds
under `loopFocus`, otherwise `findNonDisabledListIndex`, then `preventDefault()` +
`queueMicrotask(focus)`); `TabsTab.mjs:80-105` moves the highlight to the active tab *unless*
focus is already inside the list, `:180` `data-composite-item-active`, `:182`
`onKeyDownCapture` sets `isNavigatingRef`. `twenty-docs/ui/primitives/navigation/tabs.mdx:155`
and `Tabs/__tests__/Tabs.behavior.test.tsx:40-59` state the same contract: ArrowRight focuses
without selecting, Enter activates.

The reference leg could not be captured live. The probe workspace answers `getPageLayouts` with
RECORD_PAGE + RECORD_FORM only (no dashboard ⇒ no strip on `/objects/dashboards`), has 0 people
and 2 companies whose show pages render header-only, and no settings page carries a
`[role=tablist]` — there is no `[role=tab]` anywhere reachable, and the reference is read-only
so no dashboard was provisioned to make one. `parity/dashboards/routes-tabs-keys-reference-2026-12-02.json`
is the probe written for this task (it waits on `[role=tab]` count > 1); it is committed as the
record of that dead end.

Port changes, all in `crates/front-app/src/dashboard.rs`:

- `:672`/`:707` `focused_tab: RwSignal<Option<usize>>` — the highlighted item, kept apart from
  `active_tab_id`.
- `:1683` `tab_stop_index`, `:1692` `tab_stop_after_selection`, `:1700` `next_tab_highlight` —
  pure index math (arrow whitelist, Home/End resolved before the step path, wrap at the bounds,
  unavailable items skipped, `None` when the highlight cannot move).
- `:840` `move_tab_focus(key, enabled)` resolves the stop, asks `next_tab_highlight`, commits
  the highlight and returns the index; selection is untouched.
- `:1809` `rove_tab` runs the modifier guard, calls `move_tab_focus`, then
  `prevent_default()` + `stop_propagation()` + focus. `:1773` `tab_availability` / `:1791`
  `focus_tab` are the only DOM legs; `:1740` `tab_elements` scopes to this list's children and
  `:1757` `tab_is_available` reads `disabled` / `aria-disabled=true` / `[hidden]` / `[inert]`
  ancestor / zero-size rect. `:1825` `focus_is_on_a_tab` is the `TabsTab.mjs:80-105` guard.
- `:857` `set_active_tab` keeps the highlight only while focus is inside the list, so a
  router/async selection moves the single stop to the active tab and a click does not.
- `:1840-1895` `DashboardTabBar` binds one `tabindex="0"` from the derived stop (`:1885`),
  handles keydown on the `role="tablist"` container, and updates `aria-selected` /
  `data-active` through dynamic attribute closures so the button nodes — and DOM focus —
  survive a selection change instead of being rebuilt.

Measured on the running app (`:3010`, viewport 1440x900, theme light, trusted
`Input.dispatchKeyEvent` steps): `parity/dashboards/edit-nudge-tabs-keys-keys-recheck-2026-12-02.json`
(6 tabs, the bundle that is committed) and
`parity/dashboards/edit-nudge-tabs-keys-keys-2026-12-02.json` (4 tabs, same flow pre-refactor —
the two agree index-for-index); `…-keyboard-…png` shows the strip after the sequence.

| step | stop | selection | focus | verdict |
| --- | --- | --- | --- | --- |
| 04-reloaded | 5 | 5 | – | stop starts at the active tab |
| 05-first-focused | 5 | 5 | 0 | focus alone does not move the stop |
| 06-arrow-right | 0 | 5 | 0 | wraps at the bound (`loopFocus`), selection held |
| 07-arrow-right-again | 1 | 5 | 1 | arrows move focus only |
| 08-enter-activates | 1 | 1 | 1 | Enter selects, URL hash follows |
| 09-wraps-forward | 2 | 1 | 2 | selection stays behind the focus |
| 11-end / 12-home | 5 / 0 | 1 | 5 / 0 | Home/End jump to the enabled bounds |
| 13-space-activates | 0 | 0 | 0 | Space selects the highlighted tab |
| 14-shift-ignored | 0 | 0 | 0 | a modified arrow is left to the page |

Host tests (53/0 with `cargo test -j 2 -p nudge-front-app --bins dashboard`):
`the_tab_stop_starts_at_the_active_tab`, `the_arrows_move_only_the_focus`,
`the_tab_stop_skips_unavailable_tabs`, `the_tab_stop_stops_at_the_bounds_without_looping`,
`the_tab_stop_follows_an_external_selection_but_not_a_click`,
`move_tab_focus_commits_the_highlight_without_selecting`. `cargo fmt --check` and
`cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` are clean.

Tooling: `tools/capture-dashboard-edit.mjs` gains `focusSel` and `rawKey` steps (`RAW_KEY` map
above `:30`, handlers after `key`) — the existing `clickSel` calls `node.click()` without
focusing, and `Input.insertText`-style synthetic keys are not trusted, so the keyboard model
needed a real focus plus `Input.dispatchKeyEvent`.

Residuals (not defects this task closes):

- `.page-layout-tab-new` stays inside the `role="tablist"` container (`dashboard.rs:1896`),
  whereas the reference nests the tablist (`TabListRow`) and puts the add button beside it
  (`PageLayoutTabList.tsx:444-502`). The add button is not `[role=tab]`, so the stop math and
  `tab_elements` scope are unaffected; the split is deferred with the overflow work (task 6)
  because it changes strip geometry.
- The highlight is an index, which is stable while no tab can be removed or reordered — no such
  path exists yet. When it lands, `tab_elements` must also skip the items the overflow dropdown
  owns (task 6).
- The port draws the active underline with `.page-layout-tab[data-active]::after`
  (`crates/front-app/assets/dashboard.css:325-339`) instead of the reference's `Tabs.Indicator`
  element; pixel-equivalent per the earlier dashboards captures, different DOM shape.
- `data-orientation="vertical"` arrow pairing is not ported; the dashboard strip is horizontal.

## Record-index row chrome + scrollbar render (2026-12-02, record-visual-diff lane)

Authenticated people and companies grids captured on both sides (same viewport 1440x900,
theme light, clip `221,88,1218,812` css at scale 4, fresh token per run):

| clip pair | first capture | after row-chrome rules | current |
| --- | --- | --- | --- |
| people | 1.66% | 1.212% (99% of residue = scrollbar strip band) | 0.0132% (2,094 / 15,824,256 px) |
| companies | 2.42% | — | 0.6605% (field-1 width residue) |

Changes (lane files only):

- `crates/front-app/assets/parity-cells.css:278` head checkbox padding `1px 0 0`;
  `:289-301` checkbox inputs drawn as a 14x14 1px `--t-color-gray12` ring with radius 4px
  (`appearance: none`), `:checked` restores `appearance: auto`;
  `:329-358` at `min-width: 769px` the row border moves off the row element onto each cell
  (`1px solid --t-border-color-light`), the add-new row carries a `::after` separator inset
  `left: 12px`, aggregates row loses its own border.
- `crates/front-app/assets/record-table.css:269-275` `html { scrollbar-color: #ebebeb
  transparent }` / `html.dark { scrollbar-color: #222 transparent }`.
- `rust/tools/capture-record-index.mjs:332-336` clip capture taken before the full-page
  screenshot.

Scrollbar render facts measured this lane:

- The reference rule lives on the app-root container `.sxgdxmx`
  (`index-CU0Df6zP.css`: `scrollbar-color: var(--t-border-color-medium) transparent`,
  `scrollbar-width: 4px` — the width is inert there because the container is
  `overflow: clip`); the color inherits down to the scroll wrapper. Thumb measured
  8px tall centered in a 15px band, `#ebebeb` light / `#222` dark = `--t-border-color-medium`
  (`tokens-light.css:132` P3 0.922 / `tokens-dark.css:132` P3 0.133).
- The port scroller is `main.workspace-main` (`.record-table-body` does not scroll:
  clientW == scrollW); the `html` rule inherits to it, computed value equal to the
  reference chain. Live viewport, full-page and clip captures all render the stylized
  thumb (235) on both sides with the rule present.
- Chromium 158 drops `::-webkit-scrollbar` rules at parse time (loaded sheet shows
  `cssRules: []` for `/scrollbar/i`), so the webkit path is dead; `scrollbar-color`
  is the only working lever.
- Capture-tool quirk: `Page.captureScreenshot` clip re-raster occasionally paints the
  legacy classic scrollbar (193 thumb / 243 track) — 5 of ~25 runs today, independent of
  screenshot order, `Emulation.setEmulatedMedia`, rule placement (html / body / scroller)
  and hex-vs-P3 color format. When it flips, the strip band adds ~1.2% of clip area to the
  diff. Full-page captures can also paint the horizontal thumb collapsed to the band's left
  edge, so full-page pngs are supporting evidence only; the clip pair is the artifact of
  record.

Companies column source: the reference workspace stores field sizes
(180 / 104 / 150 / 150 / 150 / 170 / 170, 7 fields); the port serves
180 / 100 / 150 / 150 / 150 / 170 / 170 — field-1 is 100 vs 104 (`core."viewField".size`
matches the port's stored 100; the reference workspace state differs). Both companies grids
show no horizontal scrollbar (span 1074 < client width 1219); people grids show the stylized
thumb both sides.

Open rows:

- companies field-1 size 100 vs 104 — reference workspace state, port serves the stored
  value; changing it means writing view metadata, out of lane scope.
- chip avatar tile hue — fixture UUID hash, not a port rule.
- `gridShell` width Δ1 (DOM-shape pair, pixel-equal).
- reference show-page empty panel — reference live-state degradation; wire capture
  (`rust/parity/record-show/reference-people-show-net-wire.json`) records FindOnePerson 200
  with full data.
- port-only ARIA roles (intentional), title h1 DOM shape (pixel-equal), addNewCell box
  shape (pixel-equal).
- aggregate menu label width 134 vs 158 — `command_menu.rs`/menu surface outside lane files.
- checkbox checked-state visuals unmeasurable against the reference (synthetic clicks do
  not produce a reference render to diff; `:checked { appearance: auto }` keeps the native
  check).
- vertical scrollbar geometry not measured (only the horizontal band).

## Overlay motion — two-sided capture (2026-12-02, `feature/overlay-motion`)

Resumed the U1 overlay-motion follow-ups. Re-captured the port side live against
current-main `:3000` with `rust/tools/overlay-auth-parity.mjs`; reference leg is the
stored `rust/parity/overlays/u1auth-reference.json` (read-only app, token expired).
Evidence: `rust/parity/overlays/overlay-motion-2026-12-02.md`,
`rust/parity/overlays/overlay-motion-transition-diff.json`,
`rust/parity/overlays/u1auth-motion-before-port.json` + per-surface PNGs.

Verdict: **before == after — no motion declaration changed.** Every overlay the port
renders already animates on Twenty's tokens (`.t-menu-root`/`.t-popover-content`/
`.t-select-popup` opacity 0.15s ease-out at `primitives.css:144/:162/:202`; side-panel
width 0.3s). The three mission-flagged deltas resolve as:

- menu-options: measured 0.15s ease-out on the port (never 0s); the `all 0s` reference
  row is a listbox mis-grab. MATCHED.
- popover-sort / popover-filter: the port renders these as **inline** controls
  (`record_index.rs:3314` native `record-sort` select; `record_index.rs:3378`
  `record-filter-bar` form), not popups — no primitive node to transition. The 0.1s on
  `popover-filter.surface` is the toolbar Filter `.t-button` hover background
  (`--t-clickable-element-background-transition`), a mis-grab, not overlay motion.
- dialog-aggregate: **renders** as a `.t-menu-root` (Count/Percent/None) at 0.15s
  (`record_aggregates.rs:6`) — was flagged missing but is present. MATCHED.
- menu-column-header / dialog-add-column: **CORRECTED — this was a stale premise**. The
  record-grid-controls lane (below) landed all three controls: the column-header menu
  (`record_index.rs:1082-1088`, `:1191-1241`), the sort popup (`:3939-3995`) and the add-column
  trigger with its popover (`:1088`, `:1553-1560`, the header cell at `:5499-5531`). The port's
  `aria-haspopup="menu"` at `record_index.rs:3817` is the create-row Options button, which is a
  fourth control.

The three feature gaps this leg handed to the record-visual-diff lane (sort-as-popup, column-header
menu, add-column control) were closed by `feature/record-grid-controls`; see the section below.
Command-menu panel animates on `transform 0.3s` vs the reference `width 0.3s` (same
normal token, different property) — recorded, not in this mission's scope.

Note: `rust/UI_PARITY.md` still carries committed merge-conflict markers from the
record-visual-diff merge (`aa4ef14d`) at lines 4793 / 5761 / 5831 in the blob on both
`origin/main` and this branch; left unresolved (out of lane scope), flagged for that
merge's owner.


## User type, leaf rule and suggestion threshold (2026-12-02, main `ab0676fa`)

Measured against the live reference; full artifact and derivation in
`rust/parity/backend/user-type-parity-2026-12-02.md`.

- **Field list.** `__type(name: "User")` returns 26 fields. The port's `User` registry carried 39:
  the 13 extras the reference rejects (`avatarUrl`, `calendarStartDay`, `colorScheme`, `dateFormat`,
  `displayName`, `name`, `numberFormat`, `openRecordIn`, `timeFormat`, `timeZone`, `uiScale`,
  `userEmail`, `userId`, `userWorkspaceId`) are removed from `TYPE_REGISTRY` and from the
  `current_user` DTO (`crates/server/src/metadata/api/handlers.rs`, `current_user`).
- **Leaf rule.** `Field "X" of type "T" must have a selection of subfields. Did you mean "X { ... }"?`
  is enforced for all 114 object-typed fields of the 77 tabled types through `OBJECT_FIELD_TYPES`
  (`crates/server/src/metadata/api/selection.rs`); the table's type text is copied from the live
  reference introspection (`tools/reference-type-fields.py`).
- **Suggestion threshold.** `did_you_mean` and `enum_suggestion` now use graphql-js's
  `floor(len * 0.4) + 1` threshold and sort equal-distance options lexicographically, so
  `uiScale` answers `Did you mean "locale"?` and `userEmail` answers
  `Did you mean "email" or "userVars"?`.
- **Resolved values.** `userVars` (five-key allow-list, workspace < user < user+workspace merge),
  `previousOnboardingStatus` (last entry of `ONBOARDING_REVERSIBLE_STEP_HISTORY`),
  `isWorkspaceCreator` (the member whose `core."userWorkspace"."createdAt"` equals the workspace's
  `createdAt`) and `supportUserHash` (`null`) now answer the reference's values.
- **Client documents.** `crates/front-app/src/auth.rs:461` and
  `crates/front-app/src/settings.rs:37` select the preference block from
  `currentUser { workspaceMember { … } }`; the settings screen reads it through `member_field`.
  `calendar_wire_day` keeps the port's pinned int contract (a stored `7` is "unset" and falls back
  to the system default) — the reference stores `7` on both sides, and a live capture of the
  reference's Settings > Calendar row would settle whether it renders as Sunday.
- **Proof.** `tools/user-field-probe.py` probes 40 names on both sides: 40 / 40 identical status
  and message. `tools/user-shape-probe.py` answers the preference document `ok` with **no null
  leaf** on both sides (`user-preference-shape-2026-12-02-main.json`).

### Open rows this measurement produced

| Row | Where | Note |
| --- | --- | --- |
| 17 "port-only" fields on 16 tabled types — **CORRECTED 2026-12-02, the port was right** | `rust/tools/port-only-field-probe.py`, `rust/parity/backend/port-only-field-probe-2026-12-02.json` | the list came from comparing the reference's INTROSPECTION snapshot with the port's registry, and the reference's introspection omits queryable names (`Application.defaultRoleId`, `View.isCustom`, `NavigationMenuItem.folderId`, `Object.isUIReadOnly`, …). The query is the oracle: all **17/17** names answer identically on both sides, so the port keeps them. The remaining introspection difference is the union flattening below |
| `PageLayoutWidget.gridPosition` is read by the dashboard lane | `crates/front-app/src/dashboard.rs:41`, `:1439` | the reference exposes `position` only; removing the port extra needs the dashboard query re-pointed |
| `core."user"` carried six preference columns the reference does not have — CLOSED | `rust/crates/server/migrations/core/20260101000300_core_user_preference_columns.sql` | the reference's `core."user"` has 13 columns and none of them is a preference column; the port now drops `timeZone`/`dateFormat`/`timeFormat`/`numberFormat`/`colorScheme`/`uiScale` in a follow-up migration (the applied migration stays in place so the sqlx history stays valid), and the `the_current_user_dto_carries_the_user_preferences` test asserts the columns are gone |
| `currentUser` list resolvers — 4 of 6 CLOSED by the member/workspace lists | `rust/crates/server/src/metadata/api/handlers.rs` (`workspace_member_rows`, `user_workspace_rows`), `rust/parity/backend/user-lists-capture-2026-12-02.json` | `workspaceMembers` (16 reference keys incl. per-member `roles`), `deletedWorkspaceMembers` (5), `userWorkspaces` and `workspaces` (the 8 scalar `UserWorkspace` fields) now answer the reference's shapes; the two-sided capture records the identical key sets. The nested heavy fields of `UserWorkspace` match too: the reference answers **null** for `permissionFlags`, `objectRecordsPermissions`, `isImpersonating` and `twoFactorAuthenticationMethodSummary` on the list, and so does the port (the keys stay unset). `availableWorkspaces` is closed too (the sign-in list with the reference's empty `personalInviteToken`/`inviteHash`/`logo`/`sso` and the `WorkspaceUrls` origin). Only `currentWorkspace` still answers null |
## /metadata operation-kind gate (2026-12-02 evening, `feature/meta-op-kind`)

The reference restricts every one of its 477 `/metadata` root names to a single operation kind, and
the port dispatched on the name alone. Two-sided captures:
`rust/parity/backend/metadata-operation-kind-2026-12-02.json` (reference, read-only, `rust/parity/backend/metadata-operation-kind-probe.py`)
and `rust/parity/backend/metadata-operation-kind-port-2026-12-02.json` (branch build on :3010,
`rust/parity/backend/opkind-port-capture.sh`). The gate is `crates/server/src/metadata/api.rs:240`;
the table is `crates/server/src/metadata/api/operation_kind.rs:3`; re-measure recipe
`rust/parity/backend/opkind-recheck.sh`. Measured reference wording for a misplaced root: HTTP 200,
`Cannot query field "<name>" on type "<Query|Mutation|Subscription>".`,
`extensions.code = GRAPHQL_VALIDATION_FAILED`, keys `message`/`locations`/`extensions`.

### Open rows this measurement produced

| Row | Where | Note |
| --- | --- | --- |
| `onAgentChatEvent` answers the port's subscription-support wording | `crates/server/src/metadata/api.rs:302` | the reference answers `Entity performing the request does not have permission` with `extensions {code: FORBIDDEN, subCode: PERMISSION_DENIED, userFriendlyMessage: {id: "Sl1ElS", message: "User does not have permission."}}` plus a `path` member, i.e. the root exists and reaches an authorization check the port has no counterpart for |
| required-argument rejections carry no `locations` | `crates/server/src/metadata/api/graphql.rs:134`, `crates/server/src/metadata/api/selection.rs` (feature/meta-args owns this file) | 6 probes: message byte-identical to the reference, error keys `["extensions","message"]` vs `["extensions","locations","message"]` |
| an unexpected parameter in the request body is ignored | `crates/server/src/metadata/api.rs:133`, `crates/server/src/metadata/api/graphql.rs:109` | the reference answers HTTP 400 `Unexpected parameter "note" in the request body.` with `extensions.code = BAD_REQUEST`; the port deserializes `GraphqlRequestBody` leniently and executes the document |
| `ROOT_KINDS` has to be regenerated when a root moves | `rust/parity/backend/gen-root-kinds.py`, pins at `crates/server/src/metadata/api.rs:1018` and `crates/server/src/metadata/api/operation_kind.rs:166`, `:199` | the table is capture-derived, not hand-written: a root added to the registry without a kind row answers under no operation, and the 477-name/disjointness pin is the signal |
| REST leg of the differ depends on the probed instance's config | `rust/tools/api-surface-diff.py:1772`, `rust/parity/backend/opkind-recheck.sh` | the same branch build measured `rest=58` (29 `route-missing`) when served without `NUDGE_FRONTEND_DIST` and `rest=44` (1) with it — an instance without the app shell turns every shell path into a missing route |
| the differ's ledger group examples rotate between runs | `rust/tools/api-surface-diff.py:730` | `distinctReference`/`distinctPort` accumulate into an unordered set capped at 50, so the printed example for a group (e.g. `ID` vs `ID!`, `WorkflowRunStatusEnum` vs `TaskStatusEnum`) changes with hash order and churns rows in the generated table below |
| a misplaced root gets no did-you-mean clause on the port | `crates/server/src/metadata/api.rs:588` | the reference appends one to 214 of the misplaced-root combinations, e.g. `query { eventLogsLive { __typename } }` → `… Did you mean "eventLogs"?`; 54 of those combinations tie between two candidates and graphql-js orders ties by the schema's own field order, so the clause needs the SDL-order candidate list that `parity/backend/metadata-operation-kind-probe.py` now captures |
| subscription argument and enum order follows the alphabetized SDK file, not the live schema | `crates/server/src/metadata/api/selection.rs:7389`, `:7419`, `:8291` | the reference order is `eventLogsLive(table, fieldFilters)`, `onAgentChatEvent(threadId, agentUniversalIdentifier, threadKey, runId)` and `EventLogTable = WORKSPACE_EVENT, PAGEVIEW, OBJECT_EVENT, USAGE_EVENT, APPLICATION_LOG`; names, shapes and required flags already match and the differ compares arguments as a set, so it reports no row |
| `/metadata` introspection differs by plane and by credential | `crates/server/src/metadata/api/selection.rs:12028`, `crates/server/src/query/entry/graphql.rs:4093` | the reference refuses `__schema`/`__type` only for a credential-less request and serves the full schema to a token holder (`Subscription` with five roots on `/metadata`, `subscriptionType: null` on core `/graphql`); the port answers `GraphQL introspection has been disabled.` on `/metadata` in both states |
| the REST plane double-counted itself — 38 of the 39 `route-missing` rows were instrument blindness, not port gaps | `rust/tools/api-surface-diff.py` (merged `edebde22`), evidence `rust/parity/backend/rest-leg-auth-2026-12-03.md` + `.json` | `collect_port_routes` did `if "*" in path: continue`, so the port's single REST mount — `crates/server/src/query/entry/rest.rs:76-77` `Router::new().route("/{*path}", any(rest_endpoint))`, nested at `/rest` by `crates/server/src/routes/mod.rs` — could never enter `portDeclared`, and in-module `#[cfg(test)]` routers were harvested as production surface. After the fix: `portDeclared 105→94`, `probed 67→56`, `route-extra 45→39`, and 38 rows move to `totals.measurementGaps` (`/rest/metadata` 26, `/rest/ai-front-components` 2, `/rest/apiKeys` 2, `/rest/sdk-client` 2, `/rest/webhooks` 2, `/rest/ai` 1, `/rest/dashboards` 1, `/rest/front-component-shared-dependencies` 1, `/rest/front-components` 1). The cut is at the first `#[cfg(test)] mod`, not the first attribute, because `rest.rs:22` carries an item-level `#[cfg(test)] use` above the production router. Non-vacuity: the same predicate leaves exactly one real gap — `/application-registration-claim/github/callback`, reference **200 [authenticated]**, port answers the SPA shell. Still open: **R1** the port's `/rest` alias contract is measured at the auth gate only (401, expired token against `:3000`), so no two-sided body capture exists yet; **R2** `route-extra` is GET-probed only, which is why the 33 `/auth/*` rows read as extras (the reference declares them POST-only); **R4** the harvested catch-all surfaces as `extra-route:/{*path}`; **R5** `rest_metadata/mod.rs` has 6 multi-line `.route()` sites the collector still does not parse, so `portDeclared` is an undercount by those |

# Batch AA canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AA` (wrapper launched in background, marker vocabulary from the tracked script).
Tip under gate: `d6e57e35` (fold of core-introspection `473d11c8`). Gate window 2026-12-04T07:33:24Z to 07:38:03Z.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 (1 checking line) |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 (1 checking line) |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 (1 checking line) |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally from `harness-markers.txt`: 11 `test result:` lines, 3436 passed, 0 failed, 0 `FAILED` test lines, 0 `no space left` lines. Disk precheck `free_kib=49142208`.

`chain-final.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `commits.txt` is the mechanical list of commits carried by this push.

## Components folded in batch AA

- `12b29ff3` core-introspection `71a1cfd1` (closes #288: float literal refused in an `Int!` argument position on the core plane).
- `d6e57e35` core-introspection `473d11c8` (#304b: `__Type.possibleTypes` resolver arm, four flip-proven legs, evidence under `rust/parity/possible-types-304b-2026-12-04/`).
- `6ee28d28` #310 four `type-absent` rows recorded with the live reference contract.
- `540d9f37` #219 reference-token chronicle in the differ (8 new selftest legs).
- `bdafd5af` batch AA dispatch census: 69 rows mapped to one exclusive owner each.
- `82e73fdf` the four static legs staged while the harness leg was still in flight.

## Ledger state at verdict time

No post-AA ledger number is published in this commit: `sh rust/tools/measure-batch-ledger.sh` runs after the push, because the differ measures a build of the tip it is run from. #219 becomes decidable only at the re-measure after the chronicle has aged past the reference token TTL.
# Batch AB canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AB`. Tip under gate: `b109352b` (origin/main was `b0c5c5fc` when the gate started).

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3439 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AB

- `190bad4cd` meta-converge: #310 metadata half - declares `RichTextBody` and `IndexFilter` on the /metadata plane (`rust/crates/server/src/metadata/api/selection.rs`). Live reference probe shows a deprecated `blocknote` member on RichTextBody and a deprecated `isCustom` on IndexFilter; the implementation follows the probe, not the original brief.
- `1c41b3c8` rest-dispatch: #251 record-dispatcher last-segment rule and #252 export envelope (`rust/crates/server/src/rest_metadata/mod.rs`).

Both merges were checked with `git merge-tree --write-tree` before folding: rc 0 / 0 CONFLICT, and each delta touches only its owning lane's file.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker.

# Batch AC canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AB`. Tip under gate: `9a539f12` (origin/main was `cdce8697` when the gate started).

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3439 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AC

-  rest-dispatch: the route-missing proof set ( - before/after captures, flip-suite log, uuid nibble sweep, rule table).
-  meta-converge: the metadata-plane capture evidence for the #310 declarations.
-  auth-transport: the auth REST transport census and the stub-root audit ().

All three are EVIDENCE-ONLY: the delta against the gate tip contains 0  files, so the compiled product under this gate is identical to the batch AB tree the harness already proved (3439 passed / 0 failed). The only commit after the gate tip is , which moves the parity token tools (mint-port-token.py, nudge-token.py, seed-parity-fixture.py, api-surface-diff.py) from the REST /auth routes onto the GraphQL signIn / getAuthTokensFromLoginToken roots - .py only, 0 .rs, and the differ selftest reads rc 0. HEAD at stamp time: cdce8697.

Both merges were checked with `git merge-tree --write-tree` before folding: rc 0 / 0 CONFLICT, and each delta touches only its owning lane's file.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker.

# Batch AD canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `2f525e23`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3440 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AD

- `9ee73826` auth-transport: the invite-hash transport moved onto the metadata plane and its REST pair dropped (`rust/crates/server/src/auth/account_tokens.rs`, `rust/crates/front-app/src/pages/onboarding.rs`), plus the two-sided invite probe under `rust/parity/auth-transport-2/` and new `meta_post` legs in `rust/tools/auth-e2e.sh`. The differ's route census now lists `/auth/workspace-from-invite-hash` and `/auth/workspace-invite-hash-valid` as removed (`rust/tools/build-rest-route-artifact.py`).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `2f525e23`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AE canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `e727ad73`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3440 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

--- the AE components
- `dcfba5c7` auth-transport: the invite-hash pin flip proof (`rust/parity/auth-transport-2/FLIP-PROOF.md`) - the server pin re-inserting the deleted route reads rc 101, the frontend pin re-adding the REST constant reads rc 101, both restore to rc 0 with `TREE_DIRTY=0`.
- `fa916569` auth-transport: the invite-route capture and the metadata-root handoff (`rust/parity/auth-transport-2/INVITE-ROUTE-CAPTURE.md`, `METADATA-ROOT-HANDOFF.md`, the reference root shapes and signatures, and the lane's own seeded ledger artifact `api-surface-diff-2026-12-04-e6fe9923-auth-transport.json`).
- `96b01509` rest-dispatch: the export-envelope proof set (`rust/parity/rest-dispatch-2/export-252-2026-12-04/`, with its flip script `scripts/flip-252.sh`) and the lane's seeded ledger artifact.

All three are EVIDENCE-ONLY: the `.rs` delta of this batch against the published tip is **0 files**, so the compiled product under this gate is identical to the batch AD tree the harness already proved (3440 passed / 0 failed).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `e727ad73`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AF canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `c5cf35f8`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3440 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `c259c9ae` rest-dispatch: the framing family proof set (`rust/parity/rest-dispatch-2/framing-281-2026-12-04/` with its two capture scripts, the differ-shaped capture and the raw framing logs) plus the differ-window set (`rust/parity/rest-dispatch-2/differ-window-2026-12-04/`) and the lane's own seeded ledger artifact `api-surface-diff-335ebc47-framingbase-seeded.json`.
- `4943c6da` chat-surface: the #201 REFERENCE half of the AI chat surface - the capture instrument (`capture-ai-ref.mjs`), the DOM projector (`project-dom.py`), the light/dark named-selector artifacts with pixel captures of the AI settings surfaces, and the staged artifact set under `rust/parity/chat-surface-2/artifacts/`.

Both are EVIDENCE-ONLY: the `.rs` delta of this batch against the published tip is **0 files**, so the compiled product under this gate is identical to the batch AE tree the harness proved (3440 passed / 0 failed). The port half of the #201 pair is still owed - a capture against a stale binary is not evidence.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `c5cf35f8`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AG canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `6f71bf4d`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3447 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `584ebcf4` auth-transport: the missing-token contract, plane-scoped - `AuthError::missing_credential(path)` answers 401 ONLY for the `/auth/**` paths, while the reference answers 403 FORBIDDEN_EXCEPTION on guarded REST and 404 on `/auth/**` (the reference has no such routes); 401 lives only in the GraphQL `extensions` envelope. Changed files: `rust/crates/server/src/auth/error.rs`, `auth/middleware.rs`, `auth/workspace_lifecycle.rs`, with the proof set under `rust/parity/auth-transport-2/` (MISSING-TOKEN-CONTRACT.md, the unauth/guarded-shape captures, the plane-shapes comparison, the auth-e2e logs and the flip proof).
- `6145f9dd` chat-surface: the #201 reference-half notes for the AI chat surface.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `6f71bf4d`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AH canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `d751cff0`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3450 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `332b690d` core-introspection: the core-plane type declarations (which close 2 of the newly measured `type-missing` rows) and the #290 operator-contract work with its two-sided captures - `rust/crates/server/src/query/entry/graphql.rs` (+566) and `query/entry/schema.rs` (+6), with the proof sets under `rust/parity/framing-311-2026-12-04/`, `rust/parity/operator-message-290-2026-12-04/` and `rust/parity/type-absent-310-2026-12-04/`.
- the three clippy fixes the first gate run caught in that code (`clippy::op_ref` twice, `clippy::result_large_err` once): the comparisons use the value directly and the form-body refusal response is boxed, so `cargo clippy -j 2 --workspace --all-targets -- -D warnings` reads 0.
- the differ's core-plane TYPE-NAME leg, which scores the reference's core types against the port's published schema instead of leaving them invisible.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `d751cff0`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AI canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `fff54d7c`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3455 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `84795eee` ui-parity: the #202 Filter CTA is now the reference's floating popover - trigger rect and 18 of 19 computed properties, the popover at 322px anchored bottom-end +8px, the glass surface, the 2px close icon, the search-field focus entry and the reference's NO fade on open (the Sort popup keeps its own 0.15s ease-out). Changed files: `rust/crates/front-app/src/record_index.rs` and the CSS `rust/crates/front-app/assets/{parity-cells.css,record-filters.css,style.css}`. Proof: 5 pins with 4 flips (each rc 101 on a distinct failing test, restore rc 0, cmp-clean) and the two-sided DOM + pixel captures under `rust/parity/ui-parity-2026-12-04/`.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `227854c1`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AJ canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `da3c6f82`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3457 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `6047d0f1` core-introspection: the core-plane operator contract - the reference's allowed operators per field type (UUID 8, TEXT 12, DATE_TIME 12 with gtField/gteField/ltField/lteField, TS_VECTOR 3), the port's writers at `rust/crates/server/src/query/filter/model.rs`, and the two-sided captures under `rust/parity/operator-message-290-2026-12-04/`. The port accepted `is: "nope"` where the reference rejects it.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `da3c6f82`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AK canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `5ecafc61`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3467 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `720efa26` core-introspection: the 32 reference core filter types the port never published - one `CORE_FILTER_SHAPES` table driving BOTH `schema_type_specs()` (rust/crates/server/src/query/entry/graphql.rs:4886) and `sdl()` (rust/crates/server/src/query/entry/schema.rs:268), with the rule that a SCALAR spec must omit `inputFields` or it renders `[]`. Evidence under `rust/parity/core-types-32-2026-12-04/`.
- `6f361843` ui-parity: the four cell types made explicit in the cell path (output byte-identical to the reference) with one flip-proven pin per type and the cell-type census on both sides (`rust/parity/ui-parity-2026-12-04/`, including the reference and port pixel pairs and 9 flips).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `5ecafc61`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AL canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `02e4556e`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3467 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `98e678a8` core-introspection: the flip legs and the post-change capture behind the 32 reference core filter types, delivered after the code fold - the family measured 32 rows before and 0 after, with no new row.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `02e4556e`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AM canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `18a1a406`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3472 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `694da39d` rest-dispatch: the #294 /rest/ai surface - the reference's AI generate-text route, implemented at `rust/crates/server/src/routes/rest_app/ai_generate_text.rs` with its registration in `rust/crates/server/src/routes/mod.rs` and the dispatch in `rest_app/mod.rs`. The ledger's route-missing row for the AI generate-text surface (anchor `rust/crates/server/src/routes/mod.rs:32`) is what this closes.
- `4f8c2c33` validation-rule-management: the validation-rule management slice (1 `.rs`).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `18a1a406`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AN canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `267c6f3f`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3478 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `417101bc` meta-converge: the content-type seam - `mark_bare_content_type` in the credential rejection, honoured by `rust/crates/server/src/routes/json_charset.rs`, so the reference's BARE `application/json` for a rejected credential survives while every validation error keeps `application/json; charset=utf-8` (MATCH_CONTENTTYPE 13/13, ENVELOPE_DRIFT=0, 21 flips RC=101, module suite 365/0). Evidence under `rust/parity/metadata-op-extra-aa-2026-12-04/` and the auth-roots comparison scripts.
- `32ec6c0d` rest-dispatch: the #294 evidence set.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `267c6f3f`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AP canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `dcd59378`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3499 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `2409ebd0` mcp-tool: the MCP_TOOL execution semantics (#159, the last unexecuted workflow action type) - a new `rust/crates/server/src/workflow/actions/mcp_client.rs`, the dispatch arm in `workflow/actions/live.rs`, the step execution in `workflow/actions/exec.rs` and the module wiring in `workflow/actions/mod.rs`. The reference's contract was measured first: `WorkflowActionType 'MCP_TOOL' is not enabled` / INVALID_STEP_TYPE, with IS_MCP_SERVERS_ENABLED off for every workspace, and the port's `core."mcpServer"` registry (url/tools/isActive).
- `9e2be93c` core-introspection: the two unscored residuals (the filter members typed `JSON` at schema.rs:675/:937 and the cursor members typed `String` at graphql.rs:4632-4633/:5079 against the reference's `ConnectionCursor` / `NON_NULL(Cursor)`) plus the #289 and #230b work, in `rust/crates/server/src/query/entry/graphql.rs` and `query/entry/schema.rs`.
- `3fb93881` ui-parity: the frontend row work in `rust/crates/front-app/src/record_index.rs` (the #201 rows the lane owns, the drag-image behaviour and the empty-state header row).
- `714d71bf` meta-converge: the auth-root evidence set (the comparison scripts under `rust/parity/auth-roots-ac-2026-12-04/`); the auth roots themselves landed with the batch AN seam.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `dcd59378`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AQ canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `1a06c960`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3499 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `1a06c960` (coordinator): the visibility grant for the auth operations the metadata plane needs - 16 functions and the 11 types they exchange became `pub(crate)` in `rust/crates/server/src/auth/account_tokens.rs` and `auth/workspace_lifecycle.rs`. Visibility-only (0 added lines without `pub(crate)`), `cargo fmt --all --check` 0, `cargo clippy -j 2 --workspace --all-targets -- -D warnings` 0. This unblocks the meta-converge lane's 27 blocked auth roots and, through them, the 35 `route-extra` rows.
- the eight evidence-only commits that rode along with it (chat-surface's #201 pair scripts under `rust/parity/chat-surface-2/`, the rest-dispatch framing analysis, the chat-surface pair leg in `rust/UI_PARITY.md`) - 0 `.rs` between them and the previous gated tip.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `1a06c960`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

# Batch AR canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `c024c961`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3501 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `8d28f5f9` ui-parity: the frontend rows it owns - the keyboard-shortcuts DIALOG now exists (the reference opens one on `shift+/` and the port had none; `hotkeys.rs` owns the map, the dialog and the trigger, and the dialog primitive gained the optional close control; measured 400 wide, radius 16, `opacity 0.3s ease-out`, the 16px 2px-stroke X, the focus on the close button and Escape closing it), and the side panel now KEEPS the list route and carries the record in `?panel=` (the reference's shape) instead of replacing the route. Changed: `rust/crates/front-app/src/{hotkeys.rs,record_index.rs,side_panel.rs}` and `rust/crates/front-ui/src/components/dialog.rs`. 17 pins / 17 flips (each rc 101 on a distinct failing test, restore rc 0, cmp-clean).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `c024c961`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.

<!-- BEGIN GENERATED api-surface-diff -->

## API surface divergence (measured 2026-12-04-55cd2fbf-seeded, feature/api-surface-diff)

Instrument: `rust/tools/api-surface-diff.py`. One command re-measures everything below:
the reference is read the way the brief allows (authenticated introspection, rejected-by-construction payloads, GET probes); the port's `/metadata` surface comes from its Rust registries and is confirmed by live acceptance probes, because the port serves no introspection there.

Rows: **49** (49 API divergences, 0 data-derived), collapsed into **45 groups**. Full per-row detail: `rust/parity/backend/api-surface-diff-2026-12-04-55cd2fbf-seeded.json`.

Measured coverage, replacing the hand-made estimate:

| plane | operations | arguments | argument order | DTO fields | DTO types |
| --- | --- | --- | --- | --- | --- |
| `/metadata` | 477/477 (100.0%) | 569/569 (100.0%) | 92/92 (100.0%) | 3802/4562 (83.3%) | 357/409 (87.3%) |
| core `/graphql` | 534/534 (100.0%) | 1296/1296 (100.0%) | 268/268 (100.0%) | 15226/15226 (100.0%) | 534/534 (100.0%) |

`arguments` is the per-argument shape match (name, type, required) and `argument order` is the per-root declaration-order match over root fields declaring two or more arguments — the two are counted separately on purpose, since a port can declare the reference's argument set in a different order and score 100% on the first while a client rendering `__Type.fields.args` sees a different list. Order rows are emitted as `arg-order` with the root, the plane and the index where the two lists first diverge: `metadata` 92/92 roots match, 0 rows emitted, `core` 268/268 roots match, 0 rows emitted. The reference leg is introspected with `includeDeprecated: true` on fields and arguments, so a deprecated reference root stays in scope here; `rust/tools/measure-metadata-arg-order.py` asks for the default non-deprecated view and reports a smaller denominator for the same comparison.

Introspection meta fields (`__`-prefixed names) are excluded from every numerator and denominator on both sides, so no side gains a phantom root or DTO field. This run dropped 8 name(s) on the reference `/metadata` leg, 8 on reference core, 8 on port core and 0 from the port's `/metadata` source registries. Root fields counted before the exclusion: reference `/metadata` 477 (after: 477), reference core 534 (after: 534), port core 540 (after: 540); the port's `/metadata` ops are membership-tested live, not read from a fixed list — every name the reference introspects on any root plus every op the source registries declare is probed by name against the running port and kept only if it accepts the field (the plane serves no introspection), so a root the port serves but the parser missed surfaces and a table entry the port does not actually serve does not. 477 source ops, 477 served live after the union probe.

Enum declarations: `metadata` 110/110 compared enums identical (0 row(s)), `core` 21/21 compared enums identical (0 row(s)). Each reference `ENUM` type's value list is compared with the port's, so a value the port omits, adds, or merely re-orders now becomes a row (`enum-value-missing`, `enum-value-extra`, `enum-value-order`) instead of staying invisible, and a reference enum the port does not declare at all is `enum-absent`. On the `/metadata` leg the port's list is its `ENUM_VALUES` registry, which is the only evidence that plane offers because it serves no introspection.
Enum deprecation: each reference `ENUM` value is also introspected for `isDeprecated`/`deprecationReason`, and a deprecated value is its own row pair (`enum-value-deprecated`, `enum-value-deprecation-reason`) rather than being folded into the name-set diff - so an `enum-value-missing` on a value the reference hides from the default (non-deprecated) view no longer reads as a live-value gap on its own. `metadata` plane: 1 deprecated reference value(s), 0 row(s), `core` plane: 0 deprecated reference value(s), 0 row(s). Both planes now supply a port half: the `/metadata` leg reads `ENUM_VALUE_DEPRECATIONS` (`&[(&str, &str, &str)]`, rust/crates/server/src/metadata/api/selection.rs:7796) as a source declaration because the plane serves no introspection, and the core leg introspects the running port; a value both sides mark deprecated with the same reason is parity and emits nothing, so the rows that survive name a divergence (port omits it / declares it live / different reason). Residual: that registry has no production caller - `enum_values_view`/`enum_value_projection` are reached only from the `selection.rs` tests, and the `/metadata` responder still projects `enum_values_of`, so nothing about deprecation is served on the wire yet.
Deprecation contract beyond ENUM values: the same `isDeprecated`/`deprecationReason` pair is now scored on the four other member classes, one row per divergent (type, member) pair - `field-deprecated`, `root-field-deprecated`, `argument-deprecated`, `input-field-deprecated`. Divergent means the flags differ, or both sides mark it deprecated with different reasons. A member present on only one side gets no deprecation row here, because a name-set leg files that gap already; the measured exception is a deprecated member whose enclosing type appears in no row of the run at all, which would otherwise pass silently, so it gets a `deprecation-unmeasurable` marker naming the type. 0 deprecation row(s) plus 0 `deprecation-unmeasurable` marker row(s) survive this run. `metadata` plane: field 30/30 scored (0 row(s)), rootField 11/11 scored (0 row(s)), argument 1/1 scored (0 row(s)), inputField 8/8 scored (0 row(s)), 50 reference-deprecated member(s) over the four classes, 0 row(s), 0 unmeasurable marker row(s) of which 0 name a type no other leg filed; both halves introspected, `core` plane: field 1/1 scored (0 row(s)), rootField 0/0 scored (0 row(s)), argument 0/0 scored (0 row(s)), inputField 3/3 scored (0 row(s)), 4 reference-deprecated member(s) over the four classes, 0 row(s), 0 unmeasurable marker row(s) of which 0 name a type no other leg filed; both halves introspected. The reference publishes 51 deprecations on `/metadata` and 4 on core `/graphql` (the live capture is rust/parity/deprecation/reference-live-2026-12-03.json); the single `/metadata` enum value among them belongs to the enum leg, so these four classes cover the other 50 there. On core all 4 are in scope: `RichText.blocknote` and `RichTextFilterInput.blocknote` exist only on the reference and the two port input fields carry the reference's reason verbatim, so core emits 0 deprecation rows and only its 2 type-absent markers.

REST surface: 101 routes parsed from the pinned upstream controllers (36 of them take a path parameter), 106 routes the port registers (20 templated), 68 paths probed. Both legs are behaviour-based, not declaration diffs: a port-only path is re-probed on the reference with every HTTP method the port registers (a Nest `@Post` controller answers 404 to GET, so GET alone is not evidence of absence) and drops out as soon as a method reaches a handler; a reference-declared path is probed live on the port and resolved when a specific handler answers it. 30 `/rest/metadata/*` paths the server builds with `format!` over entities::SPECS (`rust/crates/server/src/rest_metadata/mod.rs:55`) — invisible to a literal `.route("...")` scan — are matched statically and confirmed by the live probe. Axum `{param}` and Nest `:param` spellings compare as the same segment, so 19 templated pairs count as parity without a probe; a GET probe on a templated path would have to invent identifiers, so those rows stay declaration-only. Upstream `*` wildcard mounts are not named paths, so they stay out of the paired diff but are recorded (17 mounts under `/files/application-registrations`, `/public-assets`, `/rest`, `/rest/batch`, `/s`) because the reference serves any path below them. A verb decorator listing several paths is now read in full: 7 alias path(s) the first-literal reader dropped are back in the reference denominator, including `/webhooks/cloudflare`, which was previously mis-paired as a port extra. After resolution 35 `route-extra` and 0 `route-missing` rows survive as genuine divergence; 0 extras cleared because a reference handler answered the port's own method, and 32 paths cleared as dispatcher/live-served, i.e. instrument artifacts rather than gaps.

How far the route counts can be trusted: the reference denominator is a scan of controller decorators, and this run recovered 7 paths that scan missed by reading only the first decorator literal plus 0 paths (-) that no decorator declares at all but the reference demonstrably serves, so a `route-extra` row means "no upstream controller declares this AND the running reference cannot route it with any method the port registers", which is a claim about behaviour. A `route-missing` row is weaker: 19 reference paths already live under the reference's own wildcard mounts, and both sides' record dispatchers answer unregistered paths, so those rows say the port's handler refused the probe, not that the route is unreachable. 0 path(s) answered with no body on every method and are counted as inconclusive instead of divergence, because a 204 preflight and an unroutable HEAD both carry zero bytes and prove nothing either way.

REST framing: 51 credentialed Origin-bearing comparisons over 17 paths and the GET/POST/OPTIONS methods, 1 of which diverge. empty-body-acceptance 1. The leg re-derives the facts a hand capture had recorded: content-length equals the body byte count on 34/34 reference and 34/34 port bodyful responses, no response on either side uses transfer-encoding, and the reference's caller-refusal text is matched as a body comparison; the same cross-check against `auth-framing-probe-2026-12-03-envelope-tip.json` scores exact 4, invariants 2. The fixture controls GET /healthz, GET /totally-made-up-xyz agree on both sides, so 1 divergent comparison(s) read as framing claims and 0 are filed against the harness instead. CORS headers were carried (so a zero-row result is agreement, not an untested leg): get: reference 3 name(s) on 17 comparison(s), port 3, 0 value divergence(s); options: reference 5 name(s) on 17 comparison(s), port 5, 0 value divergence(s); post: reference 3 name(s) on 17 comparison(s), port 3, 0 value divergence(s). Header *order* is not compared — the two stacks interleave their headers differently and that is not fixable from this side.

Variable coercion: 5 cases compared over `live` (status, error code, subCode, message, data-key presence): 0 diverge. The controls `control-null-at-first`, `control-valid-first` agree on both sides, so 0 row(s) read as coercion claims and 0 are filed against the harness instead. Payload/answer consistency: 1 leg(s) answered with a number their filed query never sent: `float-at-first` quotes 3.5 over `query{ people(first:2.5){ edges { node { id } } } }`. Against the pre-fix capture the same cases diverged 3 time(s), so the count change is -3

Error battery: 47 cases executed across both planes, 6 differ. Every mutation case is argument-less, which the tool enforces before it sends anything: a case carrying arguments aborts the run because an accepted mutation would write rows into the read-only reference. The battery also snapshots the person count on both sides before and after, so a write that slipped through would show up as an integrity row (people totalCount 1→1 on the reference, 1→1 on the port).

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| core/error | error-contentType | error-contentType | application/json | application/json; charset=utf-8 | `rust/crates/server/src/metadata/api.rs:992` | 5 | the reference answers this error with a bare application/json raw writer; the port's graphql_json_response emits application/json; charset=utf-8 |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileWithSignedUrl! | `rust/crates/server/src/metadata/api/selection.rs:4284` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves FileUploadTarget! | `rust/crates/server/src/metadata/api/selection.rs:4313` | 1 |  |
| core/Mutation | op-extra | root-op-extra | no reference counterpart | port serves Boolean! | `rust/crates/server/src/query/entry/graphql.rs:3833` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves Workspace! | `rust/crates/server/src/metadata/api/handlers.rs:251` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves [RecordPermissionsResult!]! | `rust/crates/server/src/metadata/api/selection.rs:4229` | 1 |  |
| core/Query | op-extra | root-op-extra | no reference counterpart | port serves SearchResultConnection! | `rust/crates/server/src/metadata/builders.rs:96` | 1 |  |
| metadata/error | error-contentType | error-contentType | application/json; charset=utf-8 | application/json | `rust/crates/server/src/metadata/api.rs:992` | 1 | the reference answers this error with a bare application/json raw writer; the port's graphql_json_response emits application/json; charset=utf-8 |
| port/metadata | introspection | introspection | __schema + __type available to an authenticated caller | __schema and __type rejected as unknown root fields | `rust/crates/server/src/metadata/api/selection.rs:12697` | 1 |  |
| rest | route-extra | rest-route-extra | reference cannot route /auth/verify-email for any method the | port registers /auth/verify-email (post) | `rust/crates/server/src/auth/account_tokens.rs:58` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/resend-email-verification-token | port registers /auth/resend-email-verification-token (post) | `rust/crates/server/src/auth/account_tokens.rs:59` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/email-password-reset-link for a | port registers /auth/email-password-reset-link (post) | `rust/crates/server/src/auth/account_tokens.rs:63` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/validate-password-reset-token f | port registers /auth/validate-password-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:67` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/update-password-via-reset-token | port registers /auth/update-password-via-reset-token (post) | `rust/crates/server/src/auth/account_tokens.rs:71` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace-invitations for any m | port registers /auth/workspace-invitations (get,post) | `rust/crates/server/src/auth/account_tokens.rs:75` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace-invitations/resend fo | port registers /auth/workspace-invitations/resend (post) | `rust/crates/server/src/auth/account_tokens.rs:79` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace-invitations/delete fo | port registers /auth/workspace-invitations/delete (post) | `rust/crates/server/src/auth/account_tokens.rs:83` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace-invitations/accept fo | port registers /auth/workspace-invitations/accept (post) | `rust/crates/server/src/auth/account_tokens.rs:87` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/check-user for any method the p | port registers /auth/check-user (post) | `rust/crates/server/src/auth/routes.rs:21` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/sign-up for any method the port | port registers /auth/sign-up (post) | `rust/crates/server/src/auth/routes.rs:22` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/login-token for any method the  | port registers /auth/login-token (post) | `rust/crates/server/src/auth/routes.rs:23` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/tokens for any method the port  | port registers /auth/tokens (post) | `rust/crates/server/src/auth/routes.rs:24` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/token for any method the port r | port registers /auth/token (post) | `rust/crates/server/src/auth/routes.rs:25` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/sign-out for any method the por | port registers /auth/sign-out (post) | `rust/crates/server/src/auth/routes.rs:26` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/me for any method the port regi | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:27` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/roles for any method the port r | port registers /auth/roles (get) | `rust/crates/server/src/auth/routes.rs:28` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/api-keys for any method the por | port registers /auth/api-keys (post) | `rust/crates/server/src/auth/routes.rs:29` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/api-keys/token for any method t | port registers /auth/api-keys/token (post) | `rust/crates/server/src/auth/routes.rs:30` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/api-keys/revoke for any method  | port registers /auth/api-keys/revoke (post) | `rust/crates/server/src/auth/routes.rs:31` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/sso/exchange-token for any meth | port registers /auth/sso/exchange-token (post) | `rust/crates/server/src/auth/sso.rs:135` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/provision for any method th | port registers /auth/otp/provision (post) | `rust/crates/server/src/auth/two_factor.rs:1845` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/provision-user for any meth | port registers /auth/otp/provision-user (post) | `rust/crates/server/src/auth/two_factor.rs:1846` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/verify for any method the p | port registers /auth/otp/verify (post) | `rust/crates/server/src/auth/two_factor.rs:1847` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/tokens for any method the p | port registers /auth/otp/tokens (post) | `rust/crates/server/src/auth/two_factor.rs:1848` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/recovery/tokens for any met | port registers /auth/otp/recovery/tokens (post) | `rust/crates/server/src/auth/two_factor.rs:1849` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/backup-codes for any method | port registers /auth/otp/backup-codes (post) | `rust/crates/server/src/auth/two_factor.rs:1850` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/backup-codes/status for any | port registers /auth/otp/backup-codes/status (get) | `rust/crates/server/src/auth/two_factor.rs:1851` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/method/delete for any metho | port registers /auth/otp/method/delete (post) | `rust/crates/server/src/auth/two_factor.rs:1852` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/otp/recovery/generate for any m | port registers /auth/otp/recovery/generate (post) | `rust/crates/server/src/auth/two_factor.rs:1853` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace for any method the po | port registers /auth/workspace (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1577` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/workspace/activate for any meth | port registers /auth/workspace/activate (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1578` | 1 | REST credential endpoints; upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus SSO callbacks under /auth |
| rest | route-extra | rest-route-extra | reference cannot route /auth/impersonate for any method the  | port registers /auth/impersonate (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1579` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | reference cannot route /auth/impersonation/tokens for any me | port registers /auth/impersonation/tokens (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1580` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest | route-extra | rest-route-extra | reference cannot route /auth/stop-impersonation for any meth | port registers /auth/stop-impersonation (post) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1581` | 1 | the port's /auth/impersonate* routes have no reference counterpart |
| rest-framing | framing | framing | http 400 ct=application/json; charset=utf-8 len=111/111 te=- | http 200 ct=application/json; charset=utf-8 len=103/103 te=- | `rust/crates/server/src/routes/mod.rs:45` | 1 | the leg sends an empty JSON body: the reference rejects it at parse time, the port answers a GraphQL error payload |

Known rows carried from earlier lanes, now measured:

- **flat preference aliases** (0 rows):  are served on the port's `User` where the reference serves them on `workspaceMember`; emitted at `-`. The front-end still reads the flat shape, so they are admitted rather than deleted.
- **chart-data error envelope** (0 rows): the HTTP status matches on both planes, so the earlier "400 vs 200" row is measured differently now — the port answers - where the reference answers -, and returns a payload where the reference returns none.
- **port-only REST routes** (35 rows): `/auth/api-keys`, `/auth/api-keys/revoke`, `/auth/api-keys/token`, `/auth/check-user`, `/auth/email-password-reset-link`, `/auth/impersonate` (+29 more) have no upstream controller and stay un-routed by the reference for every method the port registers (`cannot route` on each), anchored per row at its own registration. The extra-route leg now probes with the port's own methods, so the 0 path(s) previously claimed as extras did resolve to a live reference handler (e.g. a POST-only webhook controller that 404s to GET) and are no longer emitted.
- **route-missing resolved by the port's own behaviour** (32 rows): the reference declares these paths and the port serves them, but a literal `.route("...")` scan missed them because they are built at run time — 30 via the `/rest/metadata` dispatcher (`rust/crates/server/src/rest_metadata/mod.rs:55`, format!-registered over entities::SPECS) and the rest by a live handler answering the probe. A path clears only when its answer matches the reference's on status (exact for an error pair, 2xx-class for a success pair) and on the top-level envelope keys visible in the probed head, and only while the neutral sibling control agrees: control `/rest/companies` agrees (json[data]). Presence of a port answer alone proves nothing, because the `/rest/{*path}` record dispatcher answers any path.
- **dispatch answers that did not clear** (0 rows): none on this run. These paths are back in the `route-missing` count: the port's handler ran, but its status or envelope is not the reference's, which is the signature of the record dispatcher swallowing a path the reference declares as its own route (#251 for the last-segment identifier rule). A diverging control also lands here, since the fixture cannot prove agreement either way.
- **reference paths the reference refuses** (0 rows): none on this run. A harvested decorator whose live answer is the framework's cannot-route or the SPA shell cannot support a `route-missing` claim about the port, so the row is filed against the collector at `rust/tools/api-surface-diff.py:6935` as a measurement gap instead. This is the shape the #253 phantom took: the scan filed `/file` while the reference answered `Cannot GET /file`.
- **union fidelity classes** (0 rows): none — every reference UNION has its members declared in UNION_REGISTRY, its root reachable by `is_validated_root`, and its union-typed fields pinned in OBJECT_FIELD_TYPES. The leg reads `UNION_REGISTRY` before `TYPE_REGISTRY` — `validate_selection` consults the former via `union_members`, while a union's `TYPE_REGISTRY` tuple carries an empty member list by construction, so consulting it alone reported unions whose selections ARE validated as unvalidated. Four classes are kept separate: `union-unvalidated` (declared members differ from the reference's `possibleTypes`, so the row names the members actually declared and the ones left unvalidated), `union-absent` (neither table names the type), `union-root-unreachable` (members are declared but no `ROOT_FIELDS`/`ARG_SPECS` row makes the root eligible for `is_validated_root`, so the declaration validates nothing), and `union-field-without-leaf-pin` (the union is declared and reachable but no `OBJECT_FIELD_TYPES` triple covers its field, so a bare selection answers `errors: null` instead of the reference's "must have a selection of subfields"). By class: no rows in any class. The union probes raised 0 further row(s) of their own under the `error-*` kinds (the error-envelope family, not counted above). On the live `__typename`-under-union probe, which ran for 3 reference UNION(s), the port reports the union-name unknown-type condition on none and the reference on none. A `commandMenuItems` list-vs-connection difference stays an envelope row of its own, not a union row.
- **`__typename` counted as a root field** (1 rows): on `/metadata` the reference validates `query{ __typename objects(paging:{first:1}){…} }` and answers data while the port answers an error — `rust/crates/server/src/metadata/api/graphql.rs:196` counts the meta field as a root field, where graphql-js excludes it from the count (0 rows). On core `/graphql` both sides reject the same document with the same message, so only the envelope differs (1 rows: `contentType`).
<!-- END GENERATED api-surface-diff -->


The managed block is the batch U pre-merge snapshot (2026-12-03, artifact
`rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json`), measured the way
`differ-fidelity-run.sh` prescribes: `rust/target/debug/nudge-server` built 17:54 (the tree is main
through `7e378b07`, and `965dc9b0`/`a6320560` after it are documents only), a throwaway instance on
`:3021` with `NUDGE_FRONTEND_DIST`, the parity fixture promoted first (`targetProbe` inverses read
`MORPH_RELATION|5` before the instance started), and both tokens minted for that origin inside the run.
Movement against the previous published snapshot (`api-surface-diff-2026-12-03-instr-anchors.json`,
`:3066`, 103 rows / 59 groups / 0 gaps) is identity-diffed by `surface|kind|case`, so each half of the
139 is attributable:

- **+56 rows, all of them newly-scored kinds, 0 of them a regression.** `field-deprecated` 28,
  `root-field-deprecated` 11, `input-field-deprecated` 7, `argument-deprecated` 1 and 9
  `deprecation-unmeasurable` markers. These arrive with #229's differ leg, which now scores the
  `isDeprecated`/`deprecationReason` pair on the four member classes instead of only on enum values —
  the reference publishes 51 deprecations on `/metadata` and 4 on core `/graphql`, and #230 is the
  porting target. Of the 9 markers, 4 are the port refusing `/metadata` introspection, so the port
  half of those classes comes from source registries that carry no deprecation column (#268); the
  other 5 name a reference type the port surface does not declare at all (`IndexFilter`,
  `ObjectMetadataCommandMenuItemPayload`, `RichTextBody` on `/metadata`, `RichText`,
  `RichTextFilterInput` on core) and belong to #230.
- **−20 rows closed by landed work.** 18 are the union families: the seeded run reports
  `unionTypesValidated` 3 of 3 (`CommandMenuItemPayload`, `PageLayoutWidgetPosition`,
  `WidgetConfiguration`) where the baseline validated 1, so the two declaration rows and the sixteen
  error-battery rows keyed on union conditions drop out together (#206/#207's wire halves: the client
  query and the member-shaped answer stay open). The other 2 are
  `rest|route-missing|missing-route:/rest/open-api/{core,metadata}`, which a current build no longer
  shows — that is the measurement #250/#257 asked for, so those two open-api rows are stale, not a
  document residual.
- **The 17 `metadata/error | error-hasLocations` rows and the 12 framing rows are unchanged**, so #249
  and #180/#181 keep their sizes; the 8 `error-contentType` rows are the transport half of the same
  battery, not a new cluster.

A direct `api-surface-diff.py` run against the long-lived `:3000` process scored 224 rows on the same
binary. That number is **not** the ledger count and is kept only as attributed evidence
(`rust/parity/backend/api-surface-diff-2026-12-03-batchU-pre.json`, committed as `872cfba4`): identity
diff versus the seeded run is 85 removed / **0 added**, made of the 50 `core/dto …TargetProbe`
`dto-field-missing` rows #183 closes only when the fixture is promoted and the measuring instance is
started after it, the 15 `enum-flattened-to-string` rows #149 closes on a current build, and 20 error
and framing rows that come from an instance whose origin and environment no longer match the tokens the
run mints. `:3000` runs `/tmp/nudge-target-envelope/debug/nudge-server`, started 06:15 — before the
07:06 batch-H merges — so the family it re-shows proves the stale process, not the tree.

### Rows the capture at 2026-12-02 predates (committed, not yet re-measured)

- `core/error | error-message` (5 rows) and the companion
  `error-extensionKeys` / `error-subCode` / `error-userFriendlyMessage` rows (4 + 4 + 4): the core
  `/graphql` required-argument path now builds the reference envelope through
  `GraphQlError::missing_argument` (`rust/crates/server/src/metadata/api/errors.rs:66`), called from
  `required_object` (`rust/crates/server/src/query/entry/graphql.rs:3416`) and `required_id`
  (`rust/crates/server/src/query/entry/graphql.rs:3424`). Envelope shape is pinned by
  `errors.rs:391`, `graphql.rs:5240` and `graphql.rs:5258`. These rows stay open until
  `rust/tools/api-surface-diff.py` is re-run against a port built from this tree — the battery is
  the only two-sided evidence.
- `metadata/Subscription | op-missing` (3 rows) is untouched by this work. Measured 2026-12-02 16:44Z:
  the reference's `/metadata` plane declares five Subscription roots —
  `onEventSubscription(eventStreamId: String!): EventSubscription`,
  `logicFunctionLogs(input: LogicFunctionLogsInput!): LogicFunctionLogs!`,
  `onAgentChatEvent(threadId: UUID, agentUniversalIdentifier: UUID, threadKey: String, runId: UUID): AgentChatEvent!`,
  `eventLogsLive(table: EventLogTable!, fieldFilters: [EventLogFieldFilterInput!]): [EventLogRecord!]`,
  `exportRecords(input: CreateRecordExportInput!): RecordExport!`
  (`rust/parity/backend/subscription-refusal-reference-2026-12-02.json`). `/metadata` also rejects an
  unknown root with `Cannot query field "X" on type "Subscription".` and `EventLogRecord` has no `id`
  field (its seven fields are `event: String!`, `timestamp: DateTime!`, `userId`, `recordId`,
  `objectMetadataId: String`, `properties: JSON`, `isCustom: Boolean`); `EventLogTable` is
  `WORKSPACE_EVENT | PAGEVIEW | OBJECT_EVENT | USAGE_EVENT | APPLICATION_LOG`.
  What changed instead is the core plane's refusal shape. The core schema has no Subscription root
  (`__schema.subscriptionType` answers `null`), and the reference's answer to a subscription over
  `/graphql` is now captured rather than inferred: HTTP 200, `application/json; charset=utf-8`, body
  `{"errors":[{"message":"Schema is not configured to execute subscription operation.","locations":[{"line":1,"column":1}]}]}`
  with no `extensions` and no `data` key (`rust/crates/server/src/query/entry/graphql.rs:272`, body at
  `:410`, pinned by `graphql.rs:5278`) — byte-identical to the capture. Ordering matches too: core
  answers the auth guard before validation (`Authentication required` / `UNAUTHENTICATED` with
  `subCode` and the `userFriendlyMessage` object), `/metadata` validates first and its introspection
  is disabled only for credential-less requests, served to a valid access token.
  Open: whether the port serves all five `/metadata` roots with those argument shapes on the
  WebSocket (the differ's HTTP leg cannot reach a stream), and whether it projects `EventLogRecord`
  without an `id`.

### Reference write incident during the first battery (2026-12-02)

The battery's `page-layout-create-bad-payload` case originally sent
`mutation { createPerson(data: {}) { id } }`. That payload is *valid* to Twenty, and the port
accepts it as well, so the run persisted 4 empty people on **both** sides between
2026-12-02 08:37:21 and 08:41:05 (+07): `people { totalCount }` read 5 instead of the seeded 1.

Reference leg — removed through the reference's own API, one `destroyPerson` per request, no SQL:

- `people { totalCount }` = 1 over `/graphql` on `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`,
  with only the seeded `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed` (Bob Diaz) visible;
- a read-only `SELECT` on the reference database, schema `workspace_17jjf9u2w16ju9hkk0noxopgi`,
  table `person`: 1 row total, 0 rows with `deletedAt`, latest `createdAt` 2026-11-28;
- the same `createdAt >= 2026-12-01` scan across all 41 tables of that schema: 0 rows, so the
  oracle carries no write from any battery case.

Correction to the first version of this note: `destroyPerson` is Twenty's **hard** delete —
`destroyOne` delegates to `destroyMany` with `kind: 'delete'`
(`common-destroy-one-query-runner.service.ts:44` → `common-destroy-many-query-runner.service.ts:60`) —
so the removed rows carry no `deletedAt`; they are gone rather than sitting in a deleted scope. The
port mirrors that semantics, which is why its table also reads 1 total / 0 soft-deleted. The
`3baa2c46-cbc0-421c-8328-744f3da60b86` string in the first version is the Host prefix used for the
captures, not a workspace schema on the reference.

Port leg — the 4 rows written into the port's fixture database (schema
`workspace_2190d9uoeg8tjf8kgv258ik1y`, ids `813d2cab-0fe4-4ac7-af17-4d0df9cde818`,
`28005c81-3799-4ba2-89ce-54482f7f1635`, `974ec0f8-475e-4c2f-908e-adeade4bebf8`,
`fe6fa1bb-f968-41d2-ac26-880a28caad4d`) were still active when the reference was verified, and were
removed the same way through the port's own `/graphql` — one mutation per request, because an
aliased batch of four `destroyPerson` calls is rejected with `Duplicate root resolver`. The port
now answers `people { totalCount }` = 1 with only `bc41a498-…` visible.

The invariant is enforced by the tool rather than by intent: `assert_cases_cannot_persist` aborts
the run before it sends anything if a battery mutation case carries an argument list, and
`coverage.errorBattery.writeGuard` snapshots `people { totalCount }` on both sides before and after
the battery. The run that produced the ledger above measured reference 1→1 and port 1→1 with zero
`integrity-write` rows; any movement emits an `integrity-write` row and exits non-zero.
## Record grid controls — header menu, add-column, sort popup (2026-12-02, `feature/record-grid-controls`)

Closes the three feature gaps the overlay-motion leg handed over: the native
`record-sort` select (`record_index.rs:3314` in that leg's snapshot, now removed), the
absent column-header menu, the absent add-column control.

Measurement — `rust/tools/capture-record-index.mjs` + `rust/tools/diff-record-index.mjs`,
1440×900, light theme, `/objects/people`. Reference leg from the read-only app
(`ws-17jjf9u2…:3001`); port leg served by `rust/tools/serve-lane-bundle.sh 3140` over the
lane-private fixture DB `nudge_grid_controls` (seeded with
`rust/tools/seed-parity-fixture.py`) so the row state matches the baseline.

| leg | before | after |
| --- | --- | --- |
| `differenceCount` | 427 | 390 |
| `port-missing` | 2 (`headCellAddColumn`, `headCellLastEmpty`) | 0 |
| `style` / `aria` / `structure` / `text` | 340 / 37 / 34 / 5 | 309 / 36 / 34 / 2 |
| `sortButton` | 9 | 0 |
| `filterButton` | 10 | 1 |
| `optionsButton` | 11 | 1 |
| `headCellField1..7` | 8 each | 7 each |
| `headCellAddColumn` / `headCellLastEmpty` | 1 each | 0 |

Artifacts in `rust/parity/people-index/`: `reference-people.json`,
`nudge-people-before.json`, `nudge-people-after.json`, `diff-before.json`,
`diff-after.json`, `probe-reference.json`, `probe-port.json`, `probe-sort-anchor.json`,
`nudge-people-before.png`, `nudge-people-after.png`.

Code (lane-owned files only — `crates/server/src/metadata/api/**`, `dashboard.rs`,
`record_empty_state.rs`, `assets/primitives.css`, `front-ui/src/components/**` untouched):

- Column-header menu: item builders `record_index.rs:1178` / `:1191` (`Filter`, `Sort`,
  `Move left`/`Move right`, `Hide`), cell and trigger
  `record_index.rs:1305` / `:1359`, styles `record-table.css:427`–`:461`.
- Add-column control: header cell `record_index.rs:1801`, popover mount `:1803`,
  last-empty track `:1816`, styles `record-table.css:381`–`:403` and `:463`–`:577`.
- Sort popup replacing the native select: constants and state `record_index.rs:1558`–`:1570`,
  match rule `:1580`, option/group builders `:1587` / `:1615`, picker `:1635`, trigger
  label `:1757`, toolbar `Popover` mount `:4239` (`PopoverPlacement::BottomEnd`), apply
  path `:3803`, styles `record-table.css:570`–`:772`, toolbar trigger DOM
  `:4235`/`:4253` with the measured CSS at `parity-cells.css` (`.record-index-toolbar-button`
  group). DOM tests: `record_index.rs:5906` onward (grouping, direction, query filter,
  empty state).
- The overlay-motion row `popover-sort` is now a real primitive overlay: the popup is
  `.t-popover-content.record-sort-popover`, so it inherits that element's opacity
  transition (`primitives.css:144`).

Two-sided probe (`rust/tools/probe-grid-controls.mjs`):

- Column-header menu: 200×147 @x470 both sides (Δ1px y); items
  `Filter`/`Sort`/`Move right`/`Hide` 32h×190w r12 fs13 fw400 padding 0 4 gap 8 — row for
  row identical.
- Add-column popup: 200×256 both sides (Δ1px x, Δ7px y); search input 182×15 fs11.96 both;
  option rows 32h×175w r12 both; 17 port rows vs 16 reference rows with a different first
  label = metadata/field-list order, not CSS.
- Sort popup: dialog 320w r16 @y87.5 both; option rows 32h×310w r12 with
  `data-testid=visible-select-sort-N` both; direction 318×28 @y121.5 r8 fs11.96 fw500 both;
  close 24×24 r16 both; group labels fs11.05 fw600 (h 22 port vs 20 reference).
- Last-empty header track after `record-table.css:382`: 0×32 @x1553 on both sides.

Residuals (measured, not closed here):

- `probe-sort-anchor.json`: the port popup opens at x1029.36; a reposition pass moves it to
  x1044.36 = trigger right (1364.36) − 320, i.e. the reference value (1044.5).
  `position_popover` (`front-ui/src/components/popover.rs:270`, cite was `:103` before the popover
  merges moved the file) reads the popup rect once, in the frame before the 320px width lands,
  while the reference re-measures continuously.
  Fix belongs to the front-ui/overlay lane; repro:
  `ANCHOR_ORIGIN=… ANCHOR_TOKEN_FILE=… ANCHOR_OUT=… node rust/tools/probe-sort-popup-anchor.mjs`.
- Closed by a two-sided capture: `4a66a640` reported the sort popup landing at (0,0) when it is opened
  after the workspace-chip menu. Repro run `rust/tools/probe-sort-after-chip.mjs` (chip → Escape → Sort →
  Escape), artifacts `parity/popover/sortchip-port-2026-12-03.json` (`:3000`, seeded token) and
  `parity/popover/sortchip-reference-2026-12-03.json` (`:3001`, signed in through the reference form —
  the reference has no URL-token path, so the probe drives the email/password fields itself).
  The symptom does not reproduce: at `chip-closed` both sides report **zero** open popup candidates
  (≥120×60, visible), so no overlay owns the portal when Sort opens, and at `sort-open` the popup sits at
  its own non-zero rect on both sides. That rules out the stack bookkeeping in `overlay_support.rs:230`
  and `:247` (`push_overlay`, `is_top_overlay`) for this symptom; the live divergence is the stale
  single-pass measure in the bullet above.
  The arithmetic pins it: identical trigger rect on both sides (`x1320.859375 y55.5 43.5×24`, so
  anchor right = 1364.359375), reference left 1044.5 = right − 320 (+0.14), port left 1029.36 ⇒ the width
  `resolve_popup_anchor` used was 335.0 while the rendered box is 320px
  (`record-table.css:578-581`, `box-sizing: border-box`). `position_now` (`popover.rs:424`) returns true
  after the first successful pass and the retry loop (`:454-469`) only runs when a ref is missing, so the
  measure is never refreshed. `align_offset` defaults to 0 (`:360`) and only `layout.rs:651-652` passes
  offsets, so the 15.14px is not an offset.
  Post-Escape shape (measured, differs from the earlier assumption): both sides keep the popup mounted and
  invisible — port `data-state="closed"`, `display: flex`, `visibility: visible`, `opacity: 0`,
  `pointer-events: none`, `z-index: 2147483647`; reference `opacity: 0`, `pointer-events: none`,
  `z-index: auto`, wrapped in an absolutely-positioned `_positioner_zlrze_1` that carries
  `transform: translate(1044.5px, 87.5px)`, while the port's popup parent is unclassed/static with no
  transform. So the residual is the positioner wrapper and the stacking value, not mount/unmount.
- The reference renders toolbar and sort-direction triggers as
  `<div role="button" tabindex="0" aria-haspopup="dialog" data-base-ui-click-trigger>`
  (`probe-reference.json` → `sortPopupHtml`), whereas the primitive hardcodes a `button`
  (`popover.rs:714` `type="button"` with `POPOVER_TRIGGER_CLASS` at `:716` and `:735`). That accounts for the remaining
  `filterButton`/`optionsButton` `display: flex` vs `inline-flex` pair (flex-item
  blockification) and the `toolbarRow` geometry/aria rows, where the capture pairs the
  reference's per-trigger wrapper against the port's toolbar row — a reference-side
  mis-grab, not a port gap.
- Per-cell header rows (`headCellField1..7`, 7 each): `minWidth` 150px vs auto,
  `alignItems` normal vs center, `gap` normal vs 4px, `whiteSpace` normal vs nowrap,
  `transition` all vs `background 0.1s` (`record-table.css:299`, from the column-drag
  commit `84fc86bd`), plus the port-only `role="columnheader"` and `span.record-header-cell`
  vs `div.header-cell.record-table-column-field-N`. These cells are geometry-clean today;
  flipping the style rows changes that geometry, so they belong to the
  record-visual-diff/animation lanes.
- `--t-border-radius-md` resolves to 16px inside `@supports (corner-shape: squircle)`
  (`tokens-light.css:1027`) while Twenty's JS theme keeps `borderRadius.md` at 8px; the
  direction control is pinned to the measured literal (`record-table.css:638`), other grid
  users of `md` still inherit the scaled value.
- Sort popup height 570 vs 566.28 and 14 vs 13 probed items: the port's field list differs
  (fixture metadata), and the port's direction control is a `button` (counted by the probe)
  where the reference's is a `div[role=button]` (not counted).
- Sorting stays single-term; the reference persists the view's sort array through the
  views mutation, outside lane files.
- `recordCount` (`reference-missing`) and the `gridShell` aria rows are port-only ARIA
  recorded by earlier lanes; unchanged by this work.

Tooling changes that made the measurement honest:
`capture-record-index.mjs` resolves toolbar buttons inside `.record-index-toolbar-actions`
with a visibility filter (labels now live in `.record-index-toolbar-button-label` spans and
the header-cell menu carries hidden `Filter`/`Sort` items); `probe-grid-controls.mjs` picks
the sort popup by content (`SORT_POPUP_EXPR`), retries the toolbar click, and its
`dismiss()` no longer clicks at (900, 30) — that opened the port's command menu, whose
overlay then swallowed the Sort click.
### Task 6 closed: tab overflow measurement + More dropdown (2026-12-02, dashboard-open-tasks lane)

Commit `13642a7b`. The recorded gap was accurate: `.page-layout-tab-list` rendered every tab and
had no horizontal bound, so a wide row pushed past its container. Baseline capture
`parity/dashboards/edit-nudge-tabs-overflow-overflow18-2026-12-02.json` measured the strip at
`clientW 1171 / scrollW 1731`, `overflow-x: visible`, list `left -222` and **no** overflow control
(`more: []`) with 20 tabs on the row.

Reference contract, source-derived — the reference workspace has no dashboard and no reachable
`[role=tab]` (see the task-7 note above), and it is read-only, so there is no reference pixel leg
for this row. `calculateVisibleTabCount.ts:16-59` is the whole decision: bail to "all tabs" while
nothing is measured, stand the widest known tab in for an unmeasured one, subtract
`horizontalPadding + rightPadding + (add + gap)` from the container, then walk the tabs adding
`gap + width` and return the first index that no longer fits beside the overflow button.
`useTabListMeasurements.ts:31-66` holds `tabWidthsById`/`containerWidth`/`moreButtonWidth`/
`addButtonWidth` and derives `hiddenTabs = visibleTabs.slice(visibleTabCount)`.
`TabListHiddenMeasurements.tsx:23-79` is the offscreen mirror that feeds it: `visibility: hidden`,
`top: -9999px`, `pointer-events: none`, `aria-hidden` + `inert`, one clone per tab, the More button
measured with the **highest count it can ever show** and `disableTestId` so the live test id stays
unique, and the add control measured through `addButtonMeasurement` (`PageLayoutTabList.tsx:402-408`).
The mirror renders only when `tabsWithIcons.length > 1 && !shouldScrollTabs`
(`PageLayoutTabList.tsx:392`).

Port changes, all in `crates/front-app/src/dashboard.rs` + `assets/dashboard.css`:

- `:90-92` `MORE_TAB_LABEL` / `TAB_LIST_GAP_PX` 4 / `TAB_LIST_HORIZONTAL_PADDING_PX` 8, matching
  `TabListGap.ts` and `TabListPadding.ts`.
- `:679-683` `tab_widths` / `list_width` / `more_width` / `add_width` / `overflow_open`.
- `:1798-1845` `visible_tab_count` — the arithmetic above, argument-for-argument.
- `:1848-1900` `child_widths` / `mounted_width` / `measure_strip` / `bind_strip_listener`: the
  mirror is read one animation frame after paint (NodeRefs are empty during render) and re-read on
  window resize.
- `:872-910` `visible_count` / `hidden_tabs` / `active_tab_hidden`; `:844` `select_tab` closes the
  dropdown (reference `handleSelectTab` → `setInnerOpen(false)` on select); `:855` `move_tab_focus`
  clamps the roving range to the **rendered** prefix so a hidden tab cannot take the stop.
- `:2052-2093` the mirror row, `:2130-2196` the overflow control: `Popover` with
  `placement=BottomEnd`, trigger `span.page-layout-tab` carrying `+{n} More` + chevron and the
  active marker when the selected tab is hidden, content `div.page-layout-tab-more-items[role=menu]`
  of `button.command-menu-item[data-testid="tab-<id>"]` rows with `aria-selected` — the reference
  rows are `TabListItem`s (`TabListItem.tsx:13,48,70`), no icons on dashboard tabs.
- CSS: `.page-layout-tab-list` gained `overflow-x: hidden` (reference `TabListRow.tsx:12`), plus
  `.page-layout-tab-measure*` / `.page-layout-tab-more` blocks; `.page-layout-tab-new` shares its
  rule with the mirror's `.page-layout-tab-measure-new`.

Two bugs the capture caught, not the code read:

1. The add clone first reused the live `page-layout-tab-new` class, so the probe's
   `document.querySelector('.page-layout-tab-new button')` hit the inert mirror node — 18 clicks,
   `result: true` each, tab count unchanged at 6. The clone is now
   `.page-layout-tab-measure-new` and `the_tab_strip_lists_every_tab_and_the_new_tab_action`
   asserts the live class renders **exactly once**.
2. A `Popover` given the controlled `open` prop only reports through `on_open_change`
   (`front-ui/src/components/popover.rs:216-223`); without it the menu could never open. Wired with
   `Callback::new`, and the probe moved from `triggerState: "closed"`, `items: []` to
   `triggerState: "open"`.

After-measurement, live port captures (`:3010`, lane DB `nudge_dash_route_cap`, theme light):

- `parity/dashboards/edit-nudge-tabs-overflow-after-after3.json` at 1440x900: `clientW 1156`,
  `scrollW 1156` (equal ⇒ nothing clipped), `overflow-x: hidden`, list `left 245 / right 1401`,
  24 tabs, **14 rendered + `+10 More`** (14 + 10 = 24), `beyondRow 0`, `pastViewport 0`, More
  `withinRow true`; mirror 24 nodes, `visibility: hidden`, `top: -9999px`, `inert`, `aria-hidden`.
  Menu open: 10 items = the hidden tabs, one `aria-selected="true"`, `expanded="true"`,
  `gapX -106 / offsetY 8 / alignEnd 0 / inViewport true`. Pick: menu gone, `moreActive true` — the
  selected tab stays in the overflow and the control carries the active mark, which is what
  `PageLayoutTabList.tsx:184-189` does. Roving right from the last rendered tab wraps to index 0
  and never selects (`sel` unchanged). Cancel restores the 6-tab fixture, so the added tabs were
  staged only.
- `parity/dashboards/edit-nudge-tabs-overflow-after-afternarrow.json` at 520x900: `clientW 421`,
  `scrollW 421`, **3 rendered + `+21 More`**, 21 menu items, `beyondRow 0`, `withinRow true`.
- Screenshots `…-overflow-after3.png` / `…-menu-after3.png` (and the `afternarrow` pair); steps in
  `parity/dashboards/routes-tabs-overflow-after-2026-12-02.json`.

`the_reference_overflow_table_decides_the_visible_count` ports the reference suite's own vectors
(`calculateVisibleTabCount.test.ts:14-142`) — all ten table rows plus the unmeasured-list,
widest-known-stand-in, default-padding and empty-list cases. Host suite: **63 passed / 0 failed**;
`cargo fmt --check` clean, `RUSTFLAGS="-D warnings" cargo clippy -j 2 -p nudge-front-app --bins`
clean, `trunk build --release` warning-free (served wasm `2d0528a09d295e38`).

Still open in this row, deliberately left out of the arithmetic port:

- `rightPadding: isInIdentifierBar ? 8 : 0` (`PageLayoutTabList.tsx:166`) and the edit-mode reserve
  `width - PAGE_LAYOUT_TAB_LIST_END_DROP_ZONE_WIDTH` (`:294-310`, constant = gap = 4): the dashboard
  is never in an identifier bar, so the port folds the 4 into `right_padding` and lands the same
  number. A record-page tab strip would need the real split.
- `horizontalPadding` is a parameter upstream (its test covers the `0` case); the port fixes it at 8,
  the value the dashboard path uses.
- `shouldScrollTabs = isMobile && !canReorderTabs` (`:364`) and the mobile scroll-with-chevron
  variant are not ported; the port overflows on narrow viewports in both modes.
- `handleSelectTab`'s edit-mode settings branches (`:320-340`: re-clicking the active tab opens tab
  settings, and a pick while settings is open re-opens it) belong to task 10.
- The dropdown popup's own width/typography is measured as geometry only; no reference pixels exist.

### Lane close-out: what the reverts took and what this branch restores (2026-12-02, dashboard-open-tasks lane)

Task verdicts, with the record each one points at above:

| # | Task | Verdict | Evidence |
|---|------|---------|----------|
| 1 | persist grid position on widget update | CLOSED (reader-first) | `page_layouts.rs:906-963`, `edit-nudge-tab-url-taburl4-2026-12-02.json` steps `03`/`05`/`06` |
| 2 | `PageLayoutWidgetPosition` union read order | CLOSED | `selection.rs:691-695`, `page_layout_position.rs:3-21`, `service.rs:1681`, `position-contract-reference-2026-12-02.json` |
| 3 | bulk save accepts new rows | SERVER CLOSED, CLIENT OPEN | `roles.rs:1700` test; `dashboard.rs:1246` still one mutation per op (`require_uuid`, `page_layouts.rs:189`) |
| 4 | view-mode tabs own the URL hash | CLOSED | `dashboard.rs:952-997`, `routes-tab-url-port-2026-12-02.json` |
| 5 | picker groups Views/Front Components + direct vs dropdown add-tab | PARTIAL | picker groups and draft-view creation are ported (`dashboard.rs:926`, `:1017`, `:2366`, `:3222`) and the add-tab mode now matches the reference rule: `usePageLayoutAddTabStrategy.ts` picks `dropdown` only for a RECORD_PAGE that has inactive tabs, so a DASHBOARD is always `direct` — the port creates the tab and pushes its id (`dashboard.rs:1713`, test `a_dashboard_adds_a_tab_directly_like_the_reference`). The record-page dropdown variant stays open with the record-page layout work. The reference workspace has no dashboard, so the reference leg is source-derived (`widget-picker-grid-reference-2026-12-02.json`) and the port leg is the live `:3011` capture |
| 6 | tab overflow measurement + More dropdown | CLOSED | `dashboard.rs:1798-1845`, `edit-nudge-tabs-overflow-after-after3.json`, `…-afternarrow.json` |
| 7 | roving-focus keyboard model | CLOSED | `dashboard.rs:855`, keyboard capture cited in the task-7 section |
| 8 | grid compaction/collision | CLOSED | `dashboard.rs:483`, `:587`, `:708`, `:729`; the Rust cases are measured from `react-grid-layout@2.2.4` and pinned at `dashboard.rs:5877`, `:5894`, `:5911` |
| 9 | chart default field selection | CLOSED | the reference's `useOpportunityDefaultChartConfig` builds the selection from the opportunity object's `amount` (aggregate) and `stage` (group by) and `buildDefaultBarChartConfiguration` adds the member's `timezone` and `firstDayOfTheWeek`; the port now does the same (`dashboard.rs` `chart_defaults_from_objects`, `chart_user_preferences`, `default_widget_configuration`) |
| 10 | widget/tab settings side-panel pages | PARTIAL (tab settings CLOSED, per-type widget bodies OPEN) | the tab-settings side panel is ported and live-captured on the `:3017` lane: it opens from the active tab / new tab / duplicate, shows a **Placement** group (Move left / Move right) and a **Manage** group (Duplicate, "Reset to default" disabled with tooltip, Delete), and Delete/Move/Escape drive the real draft. Code `crates/front-app/src/dashboard_settings.rs:19` (`DashboardSettingsPanel`) + `dashboard.rs:1391`/`:1407`/`:1421` and the actions `dashboard.rs:1793-1968`, mount `dashboard.rs:3774`, widget trigger `dashboard.rs:2881`, CSS `assets/dashboard.css:909-930`. Port leg `parity/dashboards/edit-nudge-tab-settings-settings-2026-12-02.json`; reference leg SOURCE-DERIVED (the reference workspace has no dashboard, so no two-sided pixel capture) from `twenty-v2.61.0` `side-panel/pages/page-layout/components/SidePanelPageLayoutTabSettingsContent.tsx` (`canMoveLeft=currentIndex>0`, `canDelete=tabsSorted.length>1`, `canSetAsPinned=isRecordPage&&…` → a dashboard shows no Pin/Unpin, which the port mirrors). OPEN: per-widget-type settings bodies (chart series/colour/filters, iframe URL, record-table view picker) and the tab colour/filter fields |

The audit row in `parity/objective-completion-audit.md:42` states the branch "did not compile the
server TEST target (`position_node` was out of scope)". That is not reproducible on the branch:
`cargo build -j 2 -p nudge-server --tests` exits 0 at `9b6c00eb`, at the merge `07b7e6d1` and at the
lane tip `e9d199d7`. The break lived in the *merge resolution* the task 1-4 note above predicts -
resolving `service.rs` toward main keeps the `db_tests` assertion and drops the function and its call
site, which is exactly six `E0425: cannot find function 'position_node' in this scope`.

What the two reverts actually removed from main, and what this branch puts back:

- `04ca7c0f` reverts `ae89b2c4` (+591 lines): the `__typename` pins in
  `collections.rs:1162-1166` and `handlers.rs:5386-5396`, the 157-line
  `roles.rs:1700` bulk-save reconciliation test, the service-side call site, the two
  `position-contract-*.json` captures and `tools/probe-widget-position-contract.py`. Its
  `dashboard.rs` hunk was taken from main: the tree already carried both the URL-hash work and the
  overflow work, and the incoming side added nothing.
- `d3fad6e4` reverts `ad2b6947` (+282/-45): the draft-save reconciliation in `page_layouts.rs`, the
  union registration hunks in `selection.rs` and the widget-dto projection in `service.rs`.
- `ec274ffd` deletes the duplicate `position_node` (and its duplicate `db_tests` assertion) that the
  revert-of-revert reintroduced inside `service.rs`, leaving `page_layout_position.rs:3` as the only
  definition, imported by path at `service.rs:21` and called at `service.rs:1681`. A helper in its own
  module cannot be stranded from its caller the way an in-file helper can.

`0563dfab` is an ancestor of this branch, so the batch merge is a normal merge and re-applies the
content; a merge of the pre-revert lane tip would have been a no-op.

Gate legs on this tree, all against the restored content:

- `cargo fmt --all --check` - exit 0.
- `RUSTFLAGS="-D warnings" cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` - exit 0.
- `cargo build -j 2 -p nudge-front-app --tests` - exit 0.
- `cargo build -j 2 -p nudge-server --tests` - exit 0 (the leg the two reverts were justified by; it
  already exited 0 at `9b6c00eb`, at the merge `07b7e6d1` and at `e9d199d7`).
- `bash rust/tools/test-workspace.sh` - 1979 tests reported `ok`, 0 `FAILED`, before that run's
  `cargo test --workspace` process took an external `SIGTERM` inside `webhook::service::tests` (a
  second harness was starting in another worktree at the time, and the lane worktree was then removed;
  this document is carried on the branch tip, which is what `origin/feature/dashboard-open-tasks`
  holds). The nudge-server leg had already cleared every page-layout assertion in harness order:
  `page_layout_create_operations_return_the_reference_nodes`,
  `page_layout_nodes_returns_typed_layouts_with_nested_tabs_and_widgets`,
  `position_node_names_the_union_member_the_layout_mode_selects` and
  `bulk_page_layout_save_reconciles_draft_rows_and_orders_by_position` - each after the whole
  `metadata::api` module had run serially against the one shared database, which is the ordering the
  two reverts were guarding against. The front-app leg finished earlier in the same run: 357 passed /
  0 failed, including `the_reference_overflow_table_decides_the_visible_count` and
  `the_tab_strip_lists_every_tab_and_the_new_tab_action`.
| Chart widgets were created without an aggregate field — CLOSED | `rust/crates/front-app/src/dashboard.rs` (`default_widget_configuration`, `chart_defaults_from_objects`, `chart_user_preferences`) | the reference's `buildDefaultBarChartConfiguration` takes the opportunity object's `amount` field as the aggregate and `stage` as the group-by (`useOpportunityDefaultChartConfig.ts`), plus the member's `timezone` and `firstDayOfTheWeek`; the port wrote empty ids and no timezone at all, so a new chart had nothing to plot. The port now derives the same ids from the opportunity metadata and the member preferences |
| The widget picker has no Views or Front Components group — PARTIAL | `rust/crates/front-app/src/dashboard.rs` (`view_layout_items`, `view_field_inputs`, `picker_entries`, `DashboardWidgetPicker`) | the reference's picker has **four** groups in this order: Charts, Views, Other, Front Components (`SidePanelPageLayoutDashboardWidgetTypeSelect.tsx:293-380`). The port now builds Views from the first supporting object per layout, creates the reference default view fields, and lists unscoped dashboard front components. The add-tab dropdown and the record-table/front-component card renderers remain open |
| A scalar field with a sub-selection answered `NOT_FOUND` — CLOSED | `rust/crates/server/src/metadata/api/selection.rs` (`scalar_field_type`, the generated `SCALAR_FIELD_TYPES` table) | the reference answers `Field "id" must not have a selection since type "UUID!" has no subfields.` (`GRAPHQL_VALIDATION_FAILED`); the port resolved the object and answered `NOT_FOUND`. The table is generated from the reference's introspection by `rust/tools/reference-type-fields.py` |
| The credential probe's last 6 rows — CLOSED, and the probe now scores **80 / 80** on both bases | `rust/crates/server/src/query/entry/graphql.rs` (the core plane's unknown-root answer, the `currentUser` root and the request-level error shape), `rust/crates/server/src/query/entry/rest.rs` (`parse_body`, `malformed_json_response`) | the four core-`/graphql` rows now answer `Cannot query field "currentUser" on type "Query".` (and `"objects"`, `"getViews"`) with `GRAPHQL_VALIDATION_FAILED` exactly like the reference (the port used to answer `BAD_USER_INPUT` "not implemented by this endpoint" and served `currentUser` on the core plane at all), and a request-level error omits the `data` key like the reference. The two REST rows now parse the body BEFORE the credential check and answer the reference's `{message, error: "Bad Request", statusCode}` shape with the same `Unexpected token 'n', "not-json" is not valid JSON` text. Artifact: `rust/parity/backend/auth-port-probe-2026-12-02-main.json` |
| A wrong-type token answered `FORBIDDEN` / `INVALID_JWT_TOKEN_TYPE` / "Invalid token" — CLOSED | `rust/crates/server/src/auth/error.rs` (`invalid_jwt_token_type`), the token-type sites in `rust/crates/server/src/auth/middleware.rs` and `rust/crates/server/src/auth/jwt_service.rs` | the reference answers `UNAUTHENTICATED` / subCode `UNAUTHENTICATED` / "Token invalid." for a token whose type does not match the plane; the port had a distinct 403 shape. The error constructor now produces the reference's shape and the tests pin it |
| Union members are flattened in the port — the port's OWN dashboard query is rejected by the reference | `rust/crates/front-app/src/dashboard.rs:46`, `rust/crates/server/src/metadata/api/selection.rs` | the port sends `position { __typename layoutMode row column index rowSpan columnSpan heightBehavior }`; the reference answers `Cannot query field "layoutMode" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetCanvasPosition", "PageLayoutWidgetGridPosition", or "PageLayoutWidgetVerticalListPosition"?` and the port answers `ok`. A union needs the members tabled with their own field lists, the validator needs the inline-fragment rule, and the client query needs the fragments | `rust/crates/server/src/metadata/api/selection.rs` (`PageLayoutWidgetPosition`, `WidgetConfiguration`) | the reference's `PageLayoutWidgetPosition` is a union of **3** members (`PageLayoutWidgetGridPosition` 5 fields, `PageLayoutWidgetVerticalListPosition` 3, `PageLayoutWidgetCanvasPosition` 1) and `WidgetConfiguration` of **25** members; the port tables each union as ONE type carrying every member's fields, so a member-only field is accepted on the wrong variant. The member lists are captured in `rust/parity/backend/reference-type-fields-2026-12-02.json` (`unions`) |
| Union members were flattened in the port — the port's OWN dashboard query was rejected by the reference — CLOSED for the selection rule, the response shape is still open | `rust/crates/server/src/metadata/api/selection.rs` (`UNION_REGISTRY`, `validate_union_selection`), `rust/crates/front-app/src/dashboard.rs:47` | the port tabled each union as ONE type carrying every member's fields, so `position { column }` answered `ok` where the reference answers `Cannot query field "column" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"?`. The port now tables `PageLayoutWidgetPosition` (3 members) and `WidgetConfiguration` (29 members) with each member's own field list, keeps the inline fragment's type condition, answers a plain subfield on a union with the reference's wording and validates an inline fragment against that member, and sends the client query in the reference's inline-fragment form. Both sides were probed with the same 24 documents: 24/24 answers identical (`rust/parity/backend/union-selection-2026-12-02.json`). The member lists were measured from the reference (`__type(name: "…") { possibleTypes { name } }` plus a per-member field list), not from `rust/parity/backend/reference-type-fields-2026-12-02.json`, which carries no `unions` key |
| A union-typed field answers with every selected member's field — OPEN | `rust/crates/server/src/metadata/api/service.rs:2168` (`project`) | the reference resolves a union to its member and returns only that member's fields, so a grid widget's `position` is `__typename`, `layoutMode`, `row`, `column`, `rowSpan`, `columnSpan`. The port projects the requested names onto the stored JSON, so the same answer carries `index: null` and `heightBehavior: null` as well. The projection is not union-aware: it would have to drop the fields whose type condition is not the member the value's `__typename` names |
| The port serves `configuration` as a JSON leaf — OPEN | `rust/crates/server/src/metadata/api/service.rs:1681` (`page_layout_widget_dto`), `rust/crates/server/src/metadata/api/selection.rs:1220` | the reference's `WidgetConfiguration` is a union of 29 members and a field of that type must carry a selection: `Field "configuration" of type "WidgetConfiguration!" must have a selection of subfields. Did you mean "configuration { ... }"?`. The port answers the same JSON without a selection and the client keeps reading it as a leaf. The member field lists are tabled, so `configuration { ... on BarChartConfiguration { bar } }` already answers the reference's member wording; the missing piece is the sub-selection requirement and the member-shaped answer |
| A fragment spread outside a union is validated against the parent type — OPEN | `rust/crates/server/src/metadata/api/selection.rs:3587` (`validate_union_selection`) | inside a union the port answers `Fragment cannot be spread here as objects of type "PageLayoutWidgetPosition" can never be of type "PageLayoutWidget".` like the reference. Outside a union the fragment's fields are still validated against the parent type, where the reference validates them against the fragment's own condition and rejects a spread onto an unrelated type |
| The `Unknown type` suggestion list is drawn from the port's own type names — OPEN | `rust/crates/server/src/metadata/api/selection.rs:3166` (`known_type_names`) | the reference suggests from its 730 schema types; the port knows 169 of them, so a suggestion can miss names the reference offers. The port-only `Timestamp` and `Void` are excluded from the list (`PORT_ONLY_TYPE_NAMES`), and the three measured unknown-type documents answer identically |
| `currentWorkspace` answers `null` — 61 reference fields to serve | `rust/crates/server/src/metadata/api/handlers.rs` (`current_user`) | the reference's `Workspace` type has 61 fields: **42** map one-to-one onto the port's `core."workspace"` columns, **19** are derived or related (`workspaceMembersCount`, `views`, `viewFields`, `viewFilters`, `viewFilterGroups`, `viewGroups`, `viewSorts`, `defaultRole`, `workspaceCustomApplication`, `featureFlags`, `billingSubscriptions`, `installedApplications`, `currentBillingSubscription`, `isTrialAvailable`, `billingCustomer`, `billingEntitlements`, `hasValidSignedEnterpriseKey`, `hasValidEnterpriseValidityToken`, `workspaceUrls`) |

### Lane: metadata union selection (`feature/union-types`, 2026-12-02)

The reference's `/metadata` schema has two unions and the port flattened each into one type, so
the port accepted a member field read straight off the union and the port's own dashboard query
was rejected upstream.

What the port does now:

- `rust/crates/server/src/metadata/api/graphql.rs:37` and `:98` — `FieldSelection.type_condition`
  and `FragmentDefinition.type_condition` keep the `on <Type>` condition; `:589-604` stamps it on the
  fields of an inline fragment, `:427` keeps it on a named fragment, `:1018-1051` carries it through
  the spread expansion, `:1053` keeps two same-named fields apart when their conditions differ.
- `rust/crates/server/src/metadata/api/selection.rs:1220` — `UNION_REGISTRY` tables
  `PageLayoutWidgetPosition` (3 members) and `WidgetConfiguration` (29 members) with each member's
  field list, measured from the reference's own introspection.
- `rust/crates/server/src/metadata/api/selection.rs:3587` — `validate_union_selection` answers a
  plain subfield on a union with the reference's inline-fragment suggestion and validates an inline
  fragment against the member it names; `:3642` builds the suggestion (the members that carry the
  field, alphabetical, five at most); `:3187` answers an unknown type condition.
- `rust/crates/front-app/src/dashboard.rs:47` — the page layout query reads `position` through the
  reference's three inline fragments; `:3135` pins that shape, `:3150` pins the geometry reader
  against the answer the port sends.

Both sides, the same 24 documents (`rust/tools/probe-union-selection.py`, capture
`rust/parity/backend/union-selection-2026-12-02.json`):

| document | reference | port |
| --- | --- | --- |
| `position-plain-column` | Cannot query field "column" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? | Cannot query field "column" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? |
| `position-plain-layout-mode` | Cannot query field "layoutMode" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetCanvasPosition", "PageLayoutWidgetGridPosition", or "PageLayoutWidgetVerticalListPosition"? | Cannot query field "layoutMode" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetCanvasPosition", "PageLayoutWidgetGridPosition", or "PageLayoutWidgetVerticalListPosition"? |
| `position-plain-row` | Cannot query field "row" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? | Cannot query field "row" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? |
| `position-plain-row-span` | Cannot query field "rowSpan" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? | Cannot query field "rowSpan" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? |
| `position-plain-column-span` | Cannot query field "columnSpan" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? | Cannot query field "columnSpan" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? |
| `position-plain-index` | Cannot query field "index" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetVerticalListPosition"? | Cannot query field "index" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetVerticalListPosition"? |
| `position-plain-height-behavior` | Cannot query field "heightBehavior" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetVerticalListPosition"? | Cannot query field "heightBehavior" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetVerticalListPosition"? |
| `position-typename-only` | ok | ok |
| `position-inline-grid` | ok | ok |
| `position-inline-vertical-list` | ok | ok |
| `position-inline-canvas` | ok | ok |
| `position-inline-all-members` | ok | ok |
| `position-inline-unknown-member-field` | Cannot query field "nope" on type "PageLayoutWidgetGridPosition". | Cannot query field "nope" on type "PageLayoutWidgetGridPosition". |
| `position-inline-unknown-type` | Unknown type "Nope". Did you mean "Role"? | Unknown type "Nope". Did you mean "Role"? |
| `position-inline-object-type` | Fragment cannot be spread here as objects of type "PageLayoutWidgetPosition" can never be of type "PageLayoutWidget". | Fragment cannot be spread here as objects of type "PageLayoutWidgetPosition" can never be of type "PageLayoutWidget". |
| `position-inline-union-type` | Cannot query field "column" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? | Cannot query field "column" on type "PageLayoutWidgetPosition". Did you mean to use an inline fragment on "PageLayoutWidgetGridPosition"? |
| `position-inline-mixed-members` | ok | ok |
| `unknown-position-type` | Unknown type "Grid". Did you mean "ID" or "UUID"? | Unknown type "Grid". Did you mean "ID" or "UUID"? |
| `unknown-position-long-type` | Unknown type "PageLayoutWidgetGrid". Did you mean "PageLayoutWidget", "PageLayoutWidgetPosition", "PageLayoutWidgetGridPosition", "PageLayoutTab", or "PageLayoutType"? | Unknown type "PageLayoutWidgetGrid". Did you mean "PageLayoutWidget", "PageLayoutWidgetPosition", "PageLayoutWidgetGridPosition", "PageLayoutTab", or "PageLayoutType"? |
| `unknown-configuration-type` | Unknown type "NopeConfiguration". Did you mean "NotesConfiguration", "ChatConfiguration", "FilesConfiguration", "ViewConfiguration", or "FieldConfiguration"? | Unknown type "NopeConfiguration". Did you mean "NotesConfiguration", "ChatConfiguration", "FilesConfiguration", "ViewConfiguration", or "FieldConfiguration"? |
| `configuration-plain-foo` | Cannot query field "foo" on type "WidgetConfiguration". | Cannot query field "foo" on type "WidgetConfiguration". |
| `configuration-inline-member` | ok | ok |
| `configuration-inline-bad-field` | Cannot query field "bar" on type "BarChartConfiguration". | Cannot query field "bar" on type "BarChartConfiguration". |
| `position-named-fragment` | ok | ok |

The reference leg ran against `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with the read-only
credentials; the port leg ran against a second server on `127.0.0.1:3170` built from this branch
against a copy of the parity database. The reference's `WidgetConfiguration` carries **29** members,
not the 25 the ledger row claimed, and the member field lists were read from the reference rather
than from `rust/parity/backend/reference-type-fields-2026-12-02.json`, which has no `unions` key.

Gate legs on this tree:

- `cargo fmt --all --check` - exit 0.
- `cargo build -j 2 -p nudge-server --tests` - exit 0.
- `cargo test -j 2 -p nudge-server --bins metadata::api::selection` - 62 passed, 0 failed.
- `cargo test -j 2 -p nudge-front-app --bins` - 361 passed, 0 failed.
- The whole `nudge-server` test binary reports 1532 passed and 25 failed; every failure is a
  database- or Redis-gated test (`NUDGE_TEST_DATABASE_URL` / `TEST_REDIS_URL` are not set in this
  environment), unchanged by this lane.

Open rows, with the file that owns them:

- The projection is not union-aware: `rust/crates/server/src/metadata/api/service.rs:2168`.
- `configuration` is served as a JSON leaf: `rust/crates/server/src/metadata/api/service.rs:1681`.
- A fragment spread outside a union is validated against the parent type:
  `rust/crates/server/src/metadata/api/selection.rs:3587`.
- The `Unknown type` suggestion list is drawn from the port's 169 known names, the reference's
  schema has 730: `rust/crates/server/src/metadata/api/selection.rs:3166`.

## Plain-connection aggregates (2026-12-02, `feature/connection-aggregates`)

Measured before the change (`rust/parity/backend/connection-aggregates-before.json`, reference leg on
`:3001`, port leg on `:3000`, same workspace fixture):

| document | reference | port |
| --- | --- | --- |
| `people { totalCount countEmptyName countNotEmptyName }` | `{"countEmptyName":0,"countNotEmptyName":1,"totalCount":1}` | `Column "countEmptyName" does not exist on "person"` (`BAD_USER_INPUT`/`UNKNOWN_COLUMN`) |
| `people { minCreatedAt maxCreatedAt }` | `{"maxCreatedAt":"2026-11-28T16:44:12.635Z","minCreatedAt":"2026-11-28T16:44:12.635Z"}` | `Column "minCreatedAt" does not exist on "person"` |
| `people(first: 1) { totalCount countEmptyName countUniqueValuesName percentageEmptyName edges { node { id } } pageInfo { hasNextPage } }` | `countEmptyName 0`, `countUniqueValuesName 1`, `percentageEmptyName 0` beside one edge | the aggregate keys are absent from the response |
| `people(filter: {jobTitle: {is: "Nobody"}}) { totalCount countNotEmptyName }` | `{"countNotEmptyName":null,"totalCount":0}` | error, same `UNKNOWN_COLUMN` |
| `peopleGroupBy(groupBy: [name]) { totalCount countNotEmptyName }` | `[{"countNotEmptyName":1,"groupByDimensionValues":[null],"totalCount":1}]` | `Cannot query field "countNotEmptyName" on GroupByConnection` |
| `__type(name: "PersonConnection") { fields { name } }` | 84 fields | 3 (`totalCount`, `edges`, `pageInfo`) |

Upstream declares the aggregate set once and uses it for both connection types:
`packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/graphql-type-generators/object-types/connection-gql-object-type.generator.ts:52-88`
puts `aggregatedFields` ahead of `edges`/`pageInfo`, and the find-many runner executes them on a clone
of the query builder —
`packages/twenty-server/src/engine/api/common/common-query-runners/common-find-many-query-runner.service.ts:75`
(clone), `:145-146` (only the selected aggregates are added), `:183-185` (limit/offset land on the
other builder), `:224-226` (`getRawOne`, skipped entirely when nothing was selected). So the aggregate
sees the filter, the soft-delete condition and the role restrictions, but not the page window.

The generator rule, `packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/utils/get-available-aggregations-from-object-fields.util.ts`:
RELATION is the only skipped kind (`:26`); every other field gets
`countUniqueValues`/`countEmpty`/`countNotEmpty`/`percentageEmpty`/`percentageNotEmpty` (`:32-75`);
DATE and DATE_TIME add `min`/`max` (`:77-93`); BOOLEAN adds `countTrue`/`countFalse` (`:96-111`);
NUMBER adds min/max/avg/sum (`:114-146`); RATING adds min/max/avg (`:147-171`); CURRENCY adds
`<Op><Field>AmountMicros` in min, max, sum, avg order (`:172-212`); `totalCount` seeds the accumulator
(`:217-225`). NUMERIC is absent from the numeric switch, which the live schema confirms:
`AgentTurnConnection` declares 106 fields and none of them is a `min`/`max`/`avg`/`sum` over the
NUMERIC columns `cacheReadTokens` and `inputCredits`.

Empty-vs-filled is `NULLIF(CONCAT(<subfields>), '')`, not `IS NULL`, and every count-family op is
wrapped in `CASE WHEN COUNT(*) = 0 THEN NULL ELSE … END` so an empty set answers null —
`packages/twenty-server/src/engine/api/common/utils/process-aggregate.helper.ts:74`
with the ops at `:77-91` — and the concat lists per composite type come from
`packages/twenty-server/src/engine/twenty-orm/utils/get-subfields-for-aggregate-operation.util.ts:12-40`
(CURRENCY, FULL_NAME, ADDRESS, LINKS, MORPH_RELATION/ACTOR, EMAILS, PHONES, RICH_TEXT).

What the branch carries:

- `rust/crates/server/src/query/entry/schema.rs:317` — the plain `{Type}Connection` SDL block emits
  `totalCount`, the generated aggregates, then `edges`/`pageInfo`; `:366` applies the same order to
  `{Type}GroupByConnection`.
- `rust/crates/server/src/query/entry/schema.rs:699` — `group_by_aggregate_output_fields` is the
  upstream rule (only RELATION skipped, NUMERIC without the numeric family, currency ops in min/max/
  sum/avg order). `is_group_by_aggregatable_field`, the port-only narrower predicate, is gone.
- `rust/crates/server/src/query/entry/schema.rs:672` — `aggregate_sub_fields` mirrors the upstream
  concat lists.
- `rust/crates/server/src/query/runner/aggregate.rs:105` — `aggregate_columns` turns one aggregate
  into its physical columns (composite → every `compute_composite_column_name`, each one run through
  `mask_channel_restricted_sql_expression` under the parent field name) and returns the concat source
  plus the numeric source; `:319` `aggregate_expression` builds every count-family op over
  `NULLIF(CONCAT(…), '')` with the same `count(*) = 0 → NULL` guard. `masked_aggregate_field_expression` and
  `aggregate_expression_with_field_expression` are gone.
- `rust/crates/server/src/query/runner/group_by.rs:1069` and `:1077` — the group-by select list now
  calls the same two helpers, so the two planes share one rule.
- `rust/crates/server/src/query/entry/graphql.rs:1747` — `group_by_aggregate_candidates` expresses the
  rule as `Aggregate`s, currency numeric ops keeping `subFieldForNumericOperation`; the NUMERIC arm is
  dropped at `:1791`.
- `rust/crates/server/src/query/entry/graphql.rs:1089` (node-only field list), `:1101` (does the
  selection ask for anything beyond `edges`/`pageInfo`/`totalCount`) and `:1187` (the aggregate pass
  over `args.filter`, merged into the connection map) — `find_many_root` computes the requested
  aggregates the way the runner's clone does; `root_record_fields` at `:3113` takes the node slice so a
  connection-level name can no longer reach the column builder.
- `rust/crates/server/src/query/entry/graphql.rs:1838`/`:1863`/`:1865`/`:1873` — `selected_aggregates`
  with a per-shape skip list, replacing the `Cannot query field … on GroupByConnection` error the port
  raised; the reference's direct-execution path has no field validation on these roots and answers
  `null`.
- `rust/crates/server/src/query/entry/graphql.rs:2390` — `project_connection`'s final arm passes a
  selected name with no computed value through as `null`.
- `rust/crates/server/src/query/entry/graphql.rs:4296`/`:4310` — the two introspection specs list the
  same names as the SDL blocks.

Tests on this tree: `schema.rs:1009` (the generator rule, including the NUMERIC exclusion),
`schema.rs:1135` (the plain connection SDL block), `schema.rs:1174` (the concat lists),
`graphql.rs:6258` (an undeclared group-by name is skipped, not an error), `graphql.rs:8371` (DB: three
named and three unnamed people → `countEmptyName 3`, `countNotEmptyName 3`, `countUniqueValuesName 3`,
both percentages `0.5`; `first: 2` returns two edges and keeps the whole-set counts; a filter matching
nothing → `totalCount 0` with null aggregates; `countEmptyNoSuchField` and `bogus` → null).

Two-sided capture after the change, 16 documents
(`rust/parity/backend/connection-aggregates-probe.py`,
`rust/parity/backend/connection-aggregates-after.json`): the 13 value documents are byte-identical on
both legs — `plain-aggregates`, `with-edges`, `filtered`, `aggregate-unknown-field`,
`plain-unknown-field`, `record-field-on-connection`, `group-by`, `date-aggregates`, `composite-actor`,
`composite-emails`, `numeric-family`, `currency-family`, `company-aggregates`. The
`__type`/`numeric-type-declaration` legs compare name sets: `PersonConnection` 84 = 84,
`PersonGroupByConnection` 85 = 85, `AgentTurnConnection` 106 = 106, `TaskConnection` 71 = 71,
`CompanyConnection` 78 = 78, `WorkflowVersionConnection` untabled on both.

Gate legs:

- `cargo fmt --all --check` — exit 0.
- `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` — exit 0.
- `cargo build -j 2 -p nudge-server --tests` — exit 0.
- `cargo test -j 2 -p nudge-server --manifest-path rust/Cargo.toml --bins -- --test-threads=1 root_connection`
  — 2 passed, 0 failed (fresh DB on 127.0.0.1:5444 plus a dedicated redis, both torn down afterwards).
- `cargo test … --bins -- --test-threads=1 query::entry::schema::tests` — 9 passed, 0 failed.
- `cargo test … --bins` (whole server binary) — the last full run before the NUMERIC arm was dropped
  reported 1562 passed and 1 failed; the failure was this lane's own SDL assertion.

Open rows, with the file that owns them:

- Aggregate field ORDER inside a connection type still differs: the name sets match, the reference
  block starts with the `createdAt` fields and the port with `searchVector`, because the port iterates
  `object.field_ids` in its own metadata-load order — `rust/crates/server/src/query/entry/schema.rs:78-85`.
  A value probe is unaffected; an ordered introspection diff is.
- A relation connection built inside a node (`rust/crates/server/src/query/entry/graphql.rs:2625-2655`)
  and the `{singular}Duplicates` root (`:739` → `find_duplicates_root`) now declare the aggregate set
  but answer `null` for every one of them: only `find_many_root` runs the aggregate pass, and no
  reference leg was ever captured for those two roots, so the expected values are unmeasured.
- MORPH_RELATION aggregates follow the upstream declaration rule, but the composite compute path at
  `rust/crates/server/src/query/runner/aggregate.rs:105` has no two-sided capture for a morph field —
  the reference parity workspace has no such field, and provisioning rows is out of bounds.
- NUMBER/RATING/CURRENCY/BOOLEAN aggregate VALUES are pinned by port-side tests only. The reference
  workspace holds one person, two companies and no opportunities, and no row carries a numeric value,
  so `numeric-family` and `currency-family` compare two all-null answers.
### Dashboard picker groups and grid compaction (2026-12-02, dashboard-picker lane)

Scope: dashboard task 5 is partial (picker groups and draft-view creation; add-tab dropdown still
open) and task 8 is closed. The reference workspace has no dashboard row, so no reference UI was
provisioned; the reference leg is the checked-out 2.61.0 source plus executed
`react-grid-layout@2.2.4` compactor cases in
`parity/dashboards/widget-picker-grid-reference-2026-12-02.json`. The port leg is the live bundle
on `:3011` against the private `nudge_dash_edit` database.

Port changes, all in `rust/crates/front-app/src/dashboard.rs`:

- `:483` `GridItem`, `:587` `compact_layout`, `:708` `drag_widget_layout`, `:729`
  `resize_widget_layout` port the reference's vertical compactor and collision order. The measured
  gap/stack/push/drag cases are pinned at `:5877`, `:5894`, `:5911`.
- `:926` `view_layout_items` offers Table/Kanban/List/Calendar from the first object that supports
  each layout; `:1017` `view_field_inputs` builds the reference snapshot (label identifier first,
  non-relations before relations, six visible fields, size 180).
- `:1062` `pending_view_creations` only creates new or replaced views; `:2102` `run_create_view` and
  `:2140` `ensure_view_fields` make create retry-safe by reading existing `viewFields` before
  inserting the missing rows.
- `:1086` `front_components_in_picker` applies the reference's unscoped DASHBOARD availability rule;
  `:2366` `PickerEntry`, `:2394` `picker_entries` and `:3222` `DashboardWidgetPicker` render Charts,
  Views, Other and Front Components. The picker reads the signals reactively, so a late front
  component response appears without reopening it.
- `FRONT_COMPONENTS_QUERY` is a named `FindManyFrontComponents` operation. The first live capture
  caught the anonymous document paired with `operationName: FindManyFrontComponents`; the server
  answered `Unknown operation named "FindManyFrontComponents"`. The regression test is at `:6012`.

Fixture note: `nudge_dash_edit` had an Admin role but no `permissionFlag` rows, so the first save
stopped at `CreateView` with `FORBIDDEN`. The lane fixture now has the `VIEWS` flag linked to that
Admin role and one unscoped dashboard front component. No product permission was weakened.

Measured port leg:

- Picker headings: Charts, Views, Other, Front Components; items include Table, Kanban, List and
  Calendar plus the seeded Status Card.
- Picking Table creates a `RECORD_TABLE` widget at column 0/row 0, span 6x6. Save sends `CreateView`,
  `GetViewFields`, `CreateManyViewFields`, then the single bulk layout mutation. The database holds
  the widget, its `TABLE_WIDGET` view and 15 canonical view fields; reload renders the same card and
  geometry.
- Dragging the first populated-grid widget down three rows invokes the compactor: the two
  right-column widgets move from rows 12/18 to rows 0/12 while the dragged left-column widget stays
  at row 0. The before/after geometry is in the populated-grid capture.

Evidence: `parity/dashboards/widget-picker-grid-port-2026-12-02.json`,
`parity/dashboards/edit-nudge-empty-picker-picker-grid-2026-12-02-final3.json` and
`edit-nudge-populated-grid-picker-grid-2026-12-02-final3.json`, with the matching PNGs.

Still open, with the owning site:

- The record-table and front-component card bodies and the orphaned-view destroy are closed by the
  `dashboard-record-table` lane below; the add-tab mode matches the reference rule (a DASHBOARD is
  always `direct`), and the widget/tab settings side panels remain task 10 work.
- The reference UI leg remains source-derived because the read-only workspace has no dashboard.

### GraphQL `orderBy` argument parity (2026-12-02, orderby-parity lane)

The core runner accepted object and array forms but diverged on invalid directions, unknown
fields, relation ordering, composite ordering and the empty/null cases. The reference contract is
`OrderByArgProcessorService`, `resolveOrderByLeaves(strictValidation: true)` and
`CommonQueryOrderFieldParser` in the 2.61.0 tree.

Port changes:

- `rust/crates/server/src/query/runner/order_arg.rs:23` owns the parser/validator. It keeps the
  reference's object/array coercion, exact direction enum, relation/composite leaf rules,
  first-duplicate-wins deduplication and error wording.
- `rust/crates/server/src/query/runner/find_many.rs` and `group_by.rs` append the `id` tiebreaker
  only when the caller did not already order by `id`.
- `rust/crates/server/src/query/runner/mod.rs` adds `FIELD_NOT_FOUND`;
  `rust/crates/server/src/query/entry/graphql.rs` maps it into the reference's friendly GraphQL
  error set (`BAD_USER_INPUT` / `FIELD_NOT_FOUND`).
- The live probe also caught the top-level scalar wording. `order_arg.rs` now returns
  `Invalid argument: "orderBy" must be an array` for non-object/non-array top-level values.

Two-sided evidence (`rust/tools/orderby-parity-probe.py`, 19 read-only documents):

| leg | status + error verdicts |
| --- | --- |
| pristine `main` (`d2830617`) | 8 / 19 |
| patched lane | 18 / 19 |

The remaining row is `[null]`: the reference crashes with `INTERNAL_SERVER_ERROR` /
`Cannot convert undefined or null to object`; the port keeps `BAD_USER_INPUT` /
`INVALID_QUERY_INPUT` / `orderBy must be an object`. This is a deliberate safety divergence, not a
passing parity row. One-to-many relation ordering also remains a runner-level rejection because
the reference removes those fields at GraphQL validation.

Successful documents returned the same shape on both sides. Row-order parity is not claimed from
this capture: the reference fixture has one person and the lane database has none. The order plan
is pinned by the nine parser tests instead.

Artifacts: `rust/parity/backend/orderby-parity-before-2026-12-02.json`,
`rust/parity/backend/orderby-parity-after-2026-12-02.json`, `orderby-parity.patch` and
`orderby-parity-report.md`.


### Lane: dashboard widget bodies and the view lifecycle (2026-12-02, dashboard-record-table lane)

Scope: the two card bodies the picker lane left empty (`widget_content` handled only rich text,
graph and iframe) and the orphaned-view leak behind it. The reference workspace has no dashboard
row, so the reference leg is the checked-out 2.61.0 source (`widgets/record-table/`,
`widgets/front-component/`, `hooks/useCreatePendingRecordTableWidgetViews.ts`,
`hooks/usePageLayoutAddTabStrategy.ts`); the port leg is the live bundle on `:3013` against the
private `nudge_dash_edit` database.

Port changes, all in `crates/front-app/`:

- `src/dashboard_widget_body.rs` (new module, `src/main.rs:15`):
  - `:118` `load_widget_content` reads the widget's `configuration.viewId` out of the workspace
    metadata, resolves the object, the view's visible `viewFields`
    (`front_core::record_fields::view_table_fields`), the view's filters and sorts
    (`view_query::view_filter` / `view_order_by`) and loads the records.
  - `:49` `widget_layout_for_view_type` maps the reference's widget view types
    (`TABLE_WIDGET`, `KANBAN_WIDGET`, `LIST_WIDGET`, `CALENDAR_WIDGET`) onto the layouts
    `useCreatePendingRecordTableWidgetViews` / `RecordTableWidgetRendererContent.tsx` render.
  - `:233` `widget_table_grid` renders the grid: the header cells carry the field icon and label,
    the rows reuse `record_index.rs:1371` `record_table_cell`, so the label-identifier cell is the
    same chip the record index draws. The widget table drops the record-page chrome the reference
    hides for a widget (`RecordTableWidgetStatesEffect.tsx`: drag column hidden, checkbox column
    hidden, column headers read-only, empty state hidden).
  - `:92` `widget_table_style` keeps the view's own column widths in the `--record-columns` tracks.
  - `:282` `widget_layout_body` routes the other three layouts to the port's existing
    `RecordListView`, `RecordCalendarView` and `RecordKanbanView`.
  - `:408` `FrontComponentWidgetBody` renders the reference-shaped fallback.
- `src/dashboard.rs`:
  - `:3824` `widget_content` gained the `RECORD_TABLE` and `FRONT_COMPONENT` arms; `:3835`
    `record_table_content` and `:3851` `front_component_content` build them.
  - `:1095` `pending_view_destroys` collects the views the reference destroys: the view of a
    removed widget and the previous view of a widget whose `viewId` changed.
  - `:2171` `run_destroy_view` sends `mutation DestroyView`; `:2157` `is_missing_view_error`
    treats the server's `NOT_FOUND` as "already gone", which is the port's equivalent of the
    reference's `existingViewIds.has(viewId)` guard.
  - `:2012` `save` destroys the orphaned views before it creates the new ones and before the bulk
    layout mutation, the same order as `useCreatePendingRecordTableWidgetViews.ts`.
- `src/record_index.rs:1371` `record_table_cell` is now `pub` so the widget body reuses it.
- `assets/dashboard.css:246-298` the widget table's frame (the reference's
  `StyledWidgetTableOutline`: 1px light border, `radius.sm`, flex column, clipped) and the
  front-component fallback.

Measured port leg (live bundle on `:3013`, private `nudge_dash_edit`):

| measure | before | after |
| --- | --- | --- |
| record-table card body | empty (`widget_content` returned `<span />`) | 6 columns, 3 rows |
| columns rendered | 0 | Name, Address, Domain Name, Annual Revenue, Linkedin, Account Owner (the view's 6 visible `viewField`s) |
| rows rendered | 0 | 3 (the seeded Companies), first row `I / Initech / 9 Elm Street, Austin, USA / initech.test / USD / Initech` |
| table geometry | n/a | card 344px wide, table 1086px (`scrollWidth` 1086 vs `clientWidth` 344), head 33px, body 65px, cell 180x33 |
| front-component card body | empty | `Status Card` skeleton + name, `345.7 x 178` |
| orphaned view after removing the widget | `Companies Table` (id `5f925839-…`) and its 15 `viewField` rows survived | view row gone, `viewField` count 0, `mutation DestroyView` sent |

Artifacts: `parity/dashboards/edit-nudge-record-table-rows-widget-body-2026-12-02.json` (+ PNGs),
`parity/dashboards/edit-nudge-front-component-body-widget-body-2026-12-02.json` (+ PNGs),
`parity/dashboards/edit-nudge-view-destroy-widget-body-2026-12-02.json` (+ PNGs), the step files
`parity/dashboards/widget-body-steps-*.json`, the routes file
`parity/dashboards/widget-body-routes-2026-12-02.json` and the lane fixture seeder
`tools/seed-lane-company-rows.py` (3 Company rows in the private database through the port's own
core API; the reference database was not touched).

Open rows, with the owning site:

- The front-component bundle is not executed: the port's server serves no bundle route and the
  client has no bundle loader, so the card shows the reference's skeleton fallback and the
  component name (`dashboard_widget_body.rs:408`). The reference renders the component itself
  (`FrontComponentWidgetRenderer.tsx`).
- The reference's widget table is virtualized and its header is read-only but still a
  `RecordTableHeader`; the port's widget header drops the drag cell, the checkbox cell and the
  add-column button, and the widget body loads a single page of 20 rows
  (`WIDGET_RECORD_LIMIT`) with no load-more.
- The widget's kanban layout reuses the port's record-index board, which still allows dragging a
  record between groups; the reference passes `isUIEditable` into `RecordBoardWidget`.
- The add-tab dropdown is a RECORD_PAGE feature (`usePageLayoutAddTabStrategy.ts` returns
  `'dropdown'` only for a record page with inactive tabs, `'direct'` for a dashboard). The port's
  dashboard add-tab is already the direct variant, so no dropdown was ported; this closes the
  add-tab half of the task-5 row above, and the remaining task-5 half (the widget/tab settings
  side panel) is task 10 work.
- The widget body loads once per mount; the port emits no metadata SSE event for a view change,
  so a view edited elsewhere is not pushed into an open dashboard card (upstream re-renders the
  widget from its metadata store).
- The reference UI leg stays source-derived: the read-only reference workspace has no dashboard.
### `User.currentWorkspace` on the /metadata plane (2026-12-02, `feature/current-workspace`)

Closes the open row "`currentWorkspace` answers null (61 fields: 42 columns + 19 derived)"
(`rust/parity/RESUME-2026-12-02.md:146`) and the `missing-op` row for the `currentWorkspace`
/metadata root (`rust/parity/backend/api-surface-diff-2026-12-02.json`, `surface: metadata/Query`).

Measured reference contract. The reference's `Workspace` type carries **63** fields through
authenticated introspection (`__type(name:"Workspace")` on the read-only reference, 42 of them
column-backed and 19 derived plus the 2 deprecated columns `metadataVersion` and
`isInternalMessagesImportEnabled`): the 19 derived are `workspaceMembersCount`, `views`,
`viewFields`, `viewFilters`, `viewFilterGroups`, `viewGroups`, `viewSorts`, `defaultRole`,
`workspaceCustomApplication`, `featureFlags`, `billingSubscriptions`, `installedApplications`,
`currentBillingSubscription`, `isTrialAvailable`, `billingCustomer`, `billingEntitlements`,
`hasValidSignedEnterpriseKey`, `hasValidEnterpriseValidityToken`, `workspaceUrls`.
The reference's resolver is `packages/twenty-server/src/engine/core-modules/workspace/workspace.resolver.ts`
(`featureFlags:277`, `isInternalImportEnabled:290`, `aiDataPolicy:306`, `billingSubscriptions:339`,
`installedApplications:413`, `currentBillingSubscription:425`, `isTrialAvailable:438`,
`billingCustomer:457`, `workspaceMembersCount:468`, `logo:475`, `billingEntitlements:488`,
`hasValidSignedEnterpriseKey:495`, `hasValidEnterpriseValidityToken:500`, `workspaceUrls:505`,
`isGoogleAuthEnabled:510`, `isMicrosoftAuthEnabled:523`, `isPasswordAuthEnabled:531`,
`views:539`, `defaultRole:381`, `workspaceCustomApplication:392`), and `User.currentWorkspace`
itself is `packages/twenty-server/src/engine/core-modules/user/user.resolver.ts:703`.

Port changes:

- `rust/crates/server/src/metadata/api/workspace.rs:265` — `current_workspace_dto` answers the
  whole workspace: 44 column-backed fields read from `core.workspace` and the 19 derived fields.
  `workspaceMembersCount` counts `core."userWorkspace"`, `views` reuses the port's proven view
  node builder, `defaultRole` reuses the port's role node builder, `installedApplications` and
  `workspaceCustomApplication` read `core.application`, `billingEntitlements` answers the
  reference's eight keys with `CUSTOM_ROLES` granted without billing, and `isGoogleAuthEnabled`
  / `isMicrosoftAuthEnabled` are the workspace column ANDed with the deployment flag exactly as
  the reference does, and `inviteHash` is gated on the `WORKSPACE_MEMBERS` permission flag the way
  the reference's resolver gates it (`workspace.rs:240`).
- `rust/crates/server/src/metadata/api/handlers.rs:2270` — `currentUser` now answers
  `currentWorkspace`, and only builds it when the selection asks for it, so the hot `currentUser`
  query does not pay for the workspace row, the member count, the applications and the views;
  `rust/crates/server/src/metadata/api/handlers.rs:250` serves the `currentWorkspace` root.
- `rust/crates/server/src/metadata/api/selection.rs:1216` — the `Workspace` type and its
  `WorkspaceUrls`, `FeatureFlag`, `AiDataPolicy`, `AiChatAssistantProfile`, `BillingEntitlement`,
  `BillingSubscription` and `BillingCustomer` children are registered with the reference's exact
  field lists; `selection.rs:1843` adds the object rows, `selection.rs:2614` the scalar rows and
  `selection.rs:3382` the ten enums (`AiModelTier`, `AiChatAssistantMode`,
  `WorkspaceActivationStatus`, `WorkspaceDiscoverability`, `FeatureFlagKey`,
  `BillingEntitlementKey`, `SubscriptionStatus`, `SubscriptionInterval`,
  `BillingSubscriptionCollectionMethod`, `UserCreditsFallback`).
- `rust/crates/server/src/metadata/api.rs:573` — the /metadata root gate accepts
  `currentWorkspace`.
- `rust/crates/server/src/metadata/api/roles.rs:439` and
  `rust/crates/server/src/metadata/api/views.rs:207` — the existing role and view node builders
  become reusable by the workspace resolver instead of being duplicated.
- `rust/crates/server/src/auth/sso/config.rs:62` — `AUTH_GOOGLE_ENABLED` and
  `AUTH_MICROSOFT_ENABLED` become readable, matching the reference's config semantics.
- `rust/crates/server/src/metadata/api/workspace.rs:506` — the registry test pins the reference's
  accepted selection and the two rejection wordings.

Measured two-sided capture (`rust/parity/backend/current-workspace-2026-12-02.json`, produced by
`rust/tools/current-workspace-probe.py`):

- **Field set**: the reference's `User.currentWorkspace` path answers 55 of the 63 fields (the
  other two, `createdAt` and `updatedAt`, crash the reference — see the residual below); the port
  answers all 57 queried fields. **0 fields missing on the port.**
- **Values**: **42 identical, 13 different**. Ten of the thirteen are workspace-identifying
  (`id`, `inviteHash`, `subdomain`, `databaseSchema`, `workspaceCustomApplicationId`,
  `workspaceCustomApplication`, `installedApplications`, `defaultRole`, `views`,
  `workspaceMembersCount`) because the two legs read two different workspaces. The other three
  are per-workspace data or deployment data: `activationStatus` (`ACTIVE` vs `CREATED`),
  `metadataVersion` (4 vs 3) and `workspaceUrls.subdomainUrl` (the server URL).
- **Validation**: **8 of 8** documents answer byte-identically on both sides — unknown field
  (`Cannot query field "bogusZzz" on type "Workspace".`), the leaf rule on `User.currentWorkspace`
  (`Field "currentWorkspace" of type "Workspace" must have a selection of subfields.`), the leaf
  rule on the root (`... of type "Workspace!" ...`), the enum leaf rule, the scalar leaf rule, the
  object leaf rule on `workspaceUrls`, the root unknown field and the accepted selection.
- The `View` node inside `Workspace.views` answers the same 24 keys on both sides.

Residuals, with the owning site:

- The reference's `User.currentWorkspace` **crashes** on `createdAt`/`updatedAt`: the
  auth-context workspace is a JSON snapshot, so its dates arrive as strings and the reference's
  `DateTime` scalar answers
  `Expected \`DateTime.serialize("2026-11-28T16:44:11.268Z")\` to return non-nullable value,
  returned: null`, which nulls the whole `currentWorkspace`. The reference's own
  `currentWorkspace` root answers the same two timestamps correctly. The port answers them.
  Reference source: `packages/twenty-server/src/engine/core-modules/user/user.resolver.ts:164`
  (the auth-context workspace) against
  `packages/twenty-server/src/engine/core-modules/workspace/workspace.resolver.ts:139` (the root,
  a fresh read). Not reproduced as a crash.
- `isPasswordAuthEnabled` is the workspace column on the port; the reference ANDs it with
  `AUTH_PASSWORD_ENABLED`, which defaults to `true`
  (`packages/twenty-server/src/engine/core-modules/twenty-config/config-variables.ts:85`). The two
  answers coincide in every deployment the port can serve, because the port has no password-auth
  switch to add. Open at `rust/crates/server/src/metadata/api/workspace.rs` (the
  `isPasswordAuthEnabled` insert) if a disable switch is ever added.
- `aiDataPolicy` answers `null` on both sides. The reference's resolver
  (`workspace.resolver.ts:306`) calls
  `workspace-ai-data-policy.service.ts:40`, which returns the stored policy only when the
  `IS_AI_DATA_POLICY_ENABLED` feature flag is on; the port has the column but no such flag, so
  `null` is the matching answer.
- `viewFields`, `viewFilters`, `viewFilterGroups`, `viewGroups` and `viewSorts` answer `null` on
  both sides: the reference's TypeORM relations are not loaded on the workspace entity.
- `billingSubscriptions` answers `[]`, `currentBillingSubscription` and `billingCustomer` answer
  `null`, `featureFlags` answers `[]`, `hasValidSignedEnterpriseKey` and
  `hasValidEnterpriseValidityToken` answer `false` on both sides: billing and the enterprise plan
  are off in both deployments.
- `logo` answers `""` on both sides (no logo file on either workspace); with a logo file the port
  signs the file URL the way the reference's `logo` resolver does
  (`workspace.resolver.ts:475`).
- `inviteHash` is gated the way the reference's resolver gates it
  (`workspace.resolver.ts:356`): the port answers the column when the caller holds the
  `WORKSPACE_MEMBERS` permission flag or the workspace is still `PENDING_CREATION` /
  `ONGOING_CREATION`, and `null` otherwise. The parity workspace's member holds the flag, so both
  sides answer the same hash. The reference also returns `null` for an application-scoped caller;
  the port has no application-scoped caller on this plane.
- Pre-existing, not introduced here: an unknown field under `View` gets a different
  did-you-mean suggestion on the two sides (the reference suggests `Identifier`, the port
  suggests `universalIdentifier`) because the suggestion pools differ — the port's
  `did_you_mean` at `rust/crates/server/src/metadata/api/selection.rs:4190` draws from the port's
  own type names. Same row as the unknown-type suggestion list at
  `rust/UI_PARITY.md:6635`.

### REST route surface (2026-12-02, deliberate divergence)

The differ reports 29 `route-missing` and 29 `route-extra` rows against the reference. Both families
are deliberate and are recorded here so the ledger is not read as unfixed work.

- The port's own REST sign-in surface is a convenience duplicate of the reference's GraphQL auth
  roots: the port serves `signIn` and `getAuthTokensFromLoginToken` on `/metadata`
  (`crates/server/src/metadata/api/handlers.rs:1333-1358`), exactly like the reference's auth
  resolver, and additionally exposes `/auth/login-token`, `/auth/sign-up`, `/auth/me`,
  `/auth/sign-out`, `/auth/api-keys*`, `/auth/otp/*`, `/auth/roles` and the impersonation routes
  (`crates/server/src/auth/routes.rs:21-31`, `crates/server/src/auth/two_factor.rs:1949-1959`,
  `crates/server/src/auth/workspace_lifecycle.rs:1577-1578`). The port's own frontend calls them, so
  removing them would break the app rather than close a gap.
- The reference's `route-missing` rows are its OAuth/SSO controller callbacks (google and microsoft
  auth callbacks, the google/microsoft apis-auth controllers, the oauth propagator, the well-known
  and connection-provider controllers and the billing controller). Those are server-to-server OAuth
  flows that need real provider credentials; the port's SSO is GraphQL-based, so the row stays open
  with the authentication work, not with the surface differ.

Owners: `crates/server/src/auth/routes.rs:21-31`, `crates/server/src/auth/two_factor.rs:1949-1959`,
`crates/server/src/auth/workspace_lifecycle.rs:1577-1578` (port-only REST routes) and
`crates/server/src/routes/mod.rs:24` (the reference's OAuth controller paths).
## Dashboard settings panel — lane `feature/dashboard-settings-panel` (2026-12-02)

Port of the Twenty 2.61.0 dashboard tab/widget settings side panel (task 10, the last open
dashboard row). Scope is `crates/front-app/**` only. The reference workspace has no dashboard,
so the reference leg is **source-derived** (`twenty-v2.61.0`) and the port leg is a live capture
against the `:3017` lane server serving this branch's release bundle over the private
`nudge_dash_edit` DB — there is no two-sided pixel capture.

### What closed

The side panel opens from the real dashboard draft state and closes like the reference:

- Opening: re-clicking the ACTIVE tab in edit mode, creating a New Tab, or duplicating a tab
  all open Tab Settings (`dashboard.rs:1793` `open_tab_settings`, called from `select_tab` and
  `add_tab` `dashboard.rs:1775`). The new-tab/duplicate path focuses the title input
  (`focus_title=true`), the active-tab click path does not — matching the reference
  `useOpenPageLayoutTabSettings`.
- Panel shell `dashboard_settings.rs:19` `DashboardSettingsPanel` renders a right-anchored
  `aside.dashboard-settings-shell[role=dialog]` with a backdrop, an `h2.dashboard-settings-heading`
  and an `x` close button; Escape closes it (`dashboard_settings.rs:32` window keydown listener that
  skips INPUT/TEXTAREA so typing is not interrupted).
- **Placement** group (`dashboard_settings.rs:130`): the reference order `Pin tab`
  (`dashboard_settings.rs:149`), `Unpin tab` (`:158`), `Move left` (`:167`), `Move right` (`:176`),
  each shown only when `tab_settings_flags` (`dashboard.rs:1407`) allows it.
- **Manage** group (`dashboard_settings.rs:184`): Duplicate (`copy_suffix` `dashboard.rs:1421`,
  mirrors the reference's ` (Copy)` append), "Reset to default" always disabled with tooltip
  "No default configuration available for this tab", and Delete shown only when >1 tab. Disabled
  items use `aria-disabled`/`data-disabled` (not native `disabled`) so the tooltip still shows on
  hover (`dashboard_settings.rs:288`).
- Widget settings (`dashboard_settings.rs:237`) opens from the per-card `dots-vertical` trigger
  (`dashboard.rs:2881` `WidgetCardSettings`) with a **Manage** group: Replace widget
  (`begin_replace_widget` `dashboard.rs:1962`), Reset-disabled, Delete widget
  (`delete_open_widget` `dashboard.rs:1967`).
- Tab actions: `duplicate_tab` (`dashboard.rs:1853`), `delete_tab` (`:1895`), `move_tab` (`:1920`),
  `pin_tab` (`:1934`), `unpin_tab` (`:1948`), `rename_tab` (`:1845`).
- CSS: dedicated `.dashboard-settings-*` block and the `.widget-card-settings` visibility mirror of
  `.widget-card-remove` at `assets/dashboard.css:909-930`.

### Measured on the port (theme=dark, 1440×900)

`parity/dashboards/edit-nudge-tab-settings-settings-2026-12-02.json`:

- panel `box { x:940, width:500, height:900 }`, `position:fixed`,
  `transition:transform 0.3s`, `boxShadow` = `--t-box-shadow-strong`, `fontFamily` = Inter — i.e.
  `--t-side-panel-width` 500px and `--t-animation-duration-normal`.
- item `min-height:32px`, `border-radius:12px` (`--t-border-radius-md` 16 − `--t-spacing-1` 4),
  `gap:8px` (`--t-spacing-2`), `font-size:13px` (`--t-font-size-md`), `cursor:pointer`.
- Behaviour steps: single tab → items `[Duplicate, Reset(disabled)]`, `pinShown:false`; after
  Duplicate → tabs `[Tab 1, "Tab 1 (Copy)"]`, items `[Move left, Duplicate, Reset, Delete]`, title
  focused; New Tab → 3 tabs; opening the MIDDLE tab → items in exact reference order
  `[Move left, Move right, Duplicate, Reset to default, Delete]` with `pinShown:false`; Move right
  reorders `Tab 1 | Untitled | Tab 1 (Copy)`; Delete → 2 tabs and panel closes; re-click reopens;
  Escape closes; card dots → Widget Settings `[Replace widget, Reset(disabled), Delete widget]`.

### Open (deferred, not this lane)

- Per-widget-type settings bodies: the reference renders a different content page per widget type
  (`SidePanelPageLayoutWidgetSettings.tsx`) — chart series/colour/filters, iframe URL, record-table
  view picker. The port shows the shared Manage group only.
- Tab colour and visibility/filter fields on the tab page.
- Pin / Unpin: the placement section renders `Pin tab` (`IconPinned`) and `Unpin tab`
  (`IconPinnedOff`) as the first two entries in the reference's order (`getTabSettingsPlacementItems.ts`),
  wired to live reorder actions (`dashboard.rs:1934` `pin_tab` → front, `dashboard.rs:1948`
  `unpin_tab` → demote). They are gated by `tab_settings_flags` where `can_set_as_pinned=false` /
  `can_unpin=false`, mirroring the reference rule `canSetAsPinned = isRecordPage && …`: a dashboard
  is never a record page, so they correctly do not render on the dashboard capture (`pinShown:false`).
  The persisted pinned-state marker a record page needs (a flag that reorders the tab strip) is the
  record-page layout work, not this lane.

### `/metadata` agent and skills roots (2026-12-02, `feature/agent-roots-review`)

The metadata plane served 128 of the reference's 477 operations: the whole agent/messaging and
skill-catalogue surface was absent. The lane declares every one of those roots with the
reference's exact name, argument types, nullability and return type.

Port changes:

- `rust/crates/server/src/metadata/api/selection.rs:3987` `ROOT_FIELDS`, `:4559` `ROOT_TYPE_TEXTS`,
  `:5167` `ARG_SPECS`, `:7433` `ENUM_VALUES`, `:8349` `INPUT_TYPES` and `:34` `TYPE_REGISTRY` gain
  the agent/skills entries generated from the reference's 2.61.0 metadata SDL. Every table is
  purely additive: no pre-existing root, argument spec, input type, enum or registry entry was
  removed or rewritten.
- `rust/crates/server/src/metadata/api/service.rs:9866` `StubRootKind`, `:9878` `STUB_ROOTS`,
  `:11626` `stub_root`, `:11630` `stub_root_value` carry the 349 stub roots with their reference
  return types.
- `rust/crates/server/src/metadata/api/handlers.rs:253` dispatches a declared stub root and
  `:274` `stub_root` answers it: a root probed as the wrong operation kind is rejected like an
  undeclared field, and a nullable stub root answers `null` instead of an object of nulls.
- `rust/crates/server/src/metadata/api.rs:460` `is_metadata_root_field` accepts the declared stub
  roots. This file is outside the four files the lane was named for; the two guards are what make
  the stub roots reachable, and `query/`, `front-app/` and `auth/**` were not touched.

Measured with the live differ against the read-only reference (server on `:3018` with its own
database, artifact `rust/parity/backend/api-surface-diff-2026-12-02-agent-roots.json`):

| metric | before | after |
| --- | --- | --- |
| `/metadata` operations | 128/477 (26.8 %) | **472/477 (99.0 %)** |
| `/metadata` arguments | 79/133 (59.4 %) | **506/560 (90.4 %)** |
| `/metadata` DTO fields | 100 % | 100 % |
| `/metadata` DTO types | 100 % | 100 % |
| core operations / arguments / DTO | 97.4 % / 100 % / 93.0 % | unchanged |
| error battery | 8 cases differ | 8 cases differ |
| total divergence rows | 1118 | **787** |

The remaining five metadata operations are Subscription roots, which the differ does not probe (it
sends only `query` and `mutation`); they are declared with the reference's signatures.

The stubs answer reference-shaped empty values (`[]`, `null`, `false`/`0`/`""`,
`{"__typename":"…"}`), not real data: the port has no agent runtime and no skill catalogue, so the
roots exist with the reference's contract but no rows behind them. QBot's own report is kept at
`rust/parity/backend/metadata-agent-roots-report.md`.
## Core rich type shapes (2026-12-02, `feature/rich-type-shape`)

Closes the DTO field **type-shape** divergence on the core `/graphql` plane: the port flattened the
reference's rich types (`UUID!`, `Actor!`, `Position!`, `TSVector`, `BigFloat`, the composite objects,
the `{Target}Connection` wrappers) to plain scalars and list types.

Measured with `rust/tools/api-surface-diff.py`. Reference leg live on `:3001`; port leg on this
worktree's own binary served on `:3016` against the `nudge_ui_parity` database on `:5444` (token
minted for that origin, mode 0600). Baseline artifact
`rust/parity/backend/api-surface-diff-2026-12-02.json` (the section above); after artifact
`rust/parity/backend/api-surface-diff-2026-12-02-rich-type-shape.json` with
`-ledger.md` (166 groups).

| measure | before | after |
| --- | --- | --- |
| `dto-field-type` rows | 330 | **15** |
| API divergences | 1102 | 787 |
| `core/dto` divergences | 540 | 225 |
| ledger rows / groups | 1118 / 271 | 803 / 166 |
| core coverage ops / args / dtoFields / dtoTypes | 520/534 · 1262/1262 · 13903/14949 · 520/520 | unchanged (97.4% · 100% · 93.0% · 100%) |
| `/metadata` coverage dtoFields / dtoTypes | 1136/1136 · 61/61 | unchanged (100% · 100%) |

The four families this lane targeted, from `totals.byFamily`:

| family | before | after |
| --- | --- | --- |
| `core/dto/field-type-diff` | 102 | 0 |
| `core/dto/rich-type-flattened-to-scalar` | 140 | 0 |
| `core/dto/relation-emitted-as-list` | 73 | 0 |
| `core/dto/enum-flattened-to-string` | 15 | 15 (open, below) |

### Reference authority

`packages/twenty-server/src/engine/api/graphql/workspace-schema-builder/services/type-mapper.service.ts:69-78`
is the base scalar map the arms now mirror — UUID `:69`, NUMERIC → BigFloat `:74`, POSITION →
Position `:75`, RAW_JSON → GraphQLJSON `:76`, TS_VECTOR → TSVector `:78`; the scalar objects are
`graphql-types/scalars/position.scalar.ts:24` and `graphql-types/scalars/ts-vector.scalar.ts:4`.
Nullability comes from each field's own `isNullable`, and the port's standard definitions already
agree with the reference: 57 ACTOR and 28 POSITION definitions carry `is_nullable: false`
(`rust/crates/server/src/standard_objects/definitions.rs:2812`, `:3149`, `:3193`), and the reference
answers `Actor!` on 57 rows and `Position!` on 28. Verified against the live reference rather than
inferred: `WorkspaceMember` answers `calendarStartDay Int!`, `position Position!`, `createdBy Actor!`,
`name FullName!`, `searchVector TSVector`, while `Company` answers `address Address`,
`domainName Links`, `annualRevenue Currency` nullable.

### Changes — all inside `rust/crates/server/src/query/entry/graphql.rs`

| change | where |
| --- | --- |
| object `id` declared `UUID!` (was `ID!`) | `:4706` |
| metadata `id` no longer re-declared beside the built-in one | `:4709` |
| ONE_TO_MANY relation → `{Target}Connection` object (was `[TargetConnection!]!`) | `:4721` |
| `Uuid` → `UUID` | `:4726` |
| `Numeric` → `BigFloat` with metadata nullability | `:4728` |
| `MorphRelation` → target object instead of a flattened scalar | `:4729-4736` |
| `Number` split on `settings.dataType` (Int / BigFloat / Float, metadata nullability) | `:4737-4749` |
| `Position` → `Position!` / `Position` | `:4750` |
| `DateTime` → `DateTime!` / `DateTime` | `:4751` |
| `TsVector` → `TSVector` (nullable, as the reference) | `:4752` |
| `RawJson` → `JSON` with metadata nullability | `:4753` |
| `Actor` `FullName` `Links` `Emails` `Phones` `Address` `Currency` `RichText` → declared objects, nullability from metadata | `:4754-4761` |
| nullability helpers | `:3904` `declared_scalar_type`, `:3912` `declared_object_type` |
| scalar specs `BigFloat` `TSVector` `Position`, enum spec `ActorSourceEnum` | `:4273`, `:4277`, `:4281`, `:4290` |
| object specs `ActorContext` `Actor` `FullName` `SecondaryLink` `Links` `Emails` `AdditionalPhone` `Phones` `Address` `Currency` `RichText` | `:4042`, `:4051`, `:4061`, `:4069`, `:4077`, `:4086`, `:4094`, `:4103`, `:4113`, `:4127`, `:4135` |
| `__typename` for the new composite types | `:2574` Actor, `:2578-2580` Address / Currency / RichText |
| `graphql_scalar_name` fallback aligned with the arms | `:4945-4956` |
| fixture + pinning test | `:6488` `rich_type_schema`, `:6551` `introspection_pins_the_reference_rich_type_shapes` |

No file outside `query/entry/` was edited: the composite nesting already lives in the runner
(`rust/crates/server/src/query/runner/mod.rs:353-387`) and the object projection in
`graphql.rs:2609` `project_record`. The pinning test was proved non-vacuous — reverting the Actor
arm to a nullable `named_type` fails it with `left: "OBJECT", right: "NON_NULL"`.

### Types declared, value proven

Nothing here is declared-without-value. Against the running server on real rows,
`companies { edges { node { … } totalCount } }` returns no `errors` entry and yields objects:
`createdBy {source: "MANUAL", name, workspaceMemberId}`, `address {addressCity, addressCountry}`,
`annualRevenue {amountMicros, currencyCode}`, `domainName {primaryLinkUrl}`, and the many-relation
side answers `taskTargets { totalCount edges }`. The reference-shaped composites read
`Company.id UUID!`, `Company.createdBy Actor!`, `Company.updatedBy Actor!`, `Company.position Position!`,
`Company.searchVector TSVector`, `Person.name FullName`, `WorkspaceMember.name FullName!`.
Non-null is safe for the composite family because the runner always materialises the parent object
for a selected composite column (`runner/mod.rs:380-384`) even when every sub-column is NULL, and
every non-nullable scalar this lane emits was checked in the parity database: the 20
NUMERIC/NUMBER/RATING/RAW_JSON and 3 DATE_TIME names flagged `is_nullable: false` all sit on `NOT NULL`
columns, `position` is `NOT NULL` on all 28 tables and holds no NULL row, and no row anywhere has a
NULL `createdBySource`. A two-sided field-by-field comparison over 14 object types now agrees on 293
of 312 type strings including nullability (was 251 of 312 before this section).

### Open rows

15 `dto-field-type` rows remain, all `core/dto/enum-flattened-to-string`: the reference declares a
dedicated enum type, the port answers `String`.

| field | reference | port | port file:line |
| --- | --- | --- | --- |
| `WorkspaceMember.dateFormat` | `WorkspaceMemberDateFormatEnum!` | String | `rust/crates/server/src/metadata/api/handlers.rs:2027` |
| `WorkspaceMember.timeFormat` | `WorkspaceMemberTimeFormatEnum!` | String | `rust/crates/server/src/metadata/api/handlers.rs:2028` |
| `WorkspaceMember.numberFormat` | `WorkspaceMemberNumberFormatEnum!` | String | `rust/crates/server/src/metadata/api/handlers.rs:2029` |
| `MessageParticipant.role` | `MessageParticipantRoleEnum!` | String | `rust/crates/server/src/metadata/api/collections.rs:25` |
| `Task.status` | `TaskStatusEnum` | String | `rust/crates/server/src/metadata/api/selection.rs:1212` |
| `Opportunity.stage` | `OpportunityStageEnum!` | String | `rust/crates/server/src/metadata/api/service.rs:5560` |
| `MessageCampaign.status` | `MessageCampaignStatusEnum!` | String | `rust/crates/server/src/metadata/api/selection.rs:1212` |
| `AgentChatThread.conversationType` | `AgentChatThreadConversationTypeEnum!` | String | `rust/crates/server/src/standard_objects/definitions.rs:131` |
| `Blocklist.scope` | `BlocklistScopeEnum!` | String | `rust/crates/server/src/metadata/api/collections.rs:443` |
| `CallRecording.recordingRequestStatus` | `CallRecordingRecordingRequestStatusEnum!` | String | `rust/crates/server/src/standard_objects/definitions.rs:5432` |
| `CallRecording.status` | `CallRecordingStatusEnum!` | String | `rust/crates/server/src/metadata/api/selection.rs:1212` |
| `WorkflowRun.status` | `WorkflowRunStatusEnum!` | String | `rust/crates/server/src/metadata/api/selection.rs:1212` |
| `CalendarEventParticipant.responseStatus` | `CalendarEventParticipantResponseStatusEnum!` | String | `rust/crates/server/src/standard_objects/definitions.rs:4825` |
| `MessageChannelMessageAssociation.direction` | `MessageChannelMessageAssociationDirectionEnum!` | String | `rust/crates/server/src/metadata/api/selection.rs:871` |
| `Attachment.fileCategory` | `AttachmentFileCategoryEnum!` | String | `rust/crates/server/src/standard_objects/definitions.rs:3120` |

Not taken here, and why: none of these enum names exists in the port's `ENUM_VALUES` registry
(`rust/crates/server/src/metadata/api/selection.rs:3245`), and no fixture proves the port's stored
values line up with the reference's members — declaring the enum without that proof produces exactly
the declared-type-answers-broken-values case this lane is meant to avoid. The reference's member
lists for all 15 enums are captured in `/tmp/rich-ref-enums.json`. Six of the 15 rows are declared
outside this lane's ownership (`handlers.rs`, `definitions.rs`, `collections.rs`, `service.rs`), so
the follow-up lane has to own those files too.

Also open, invisible to the instrument because it strips `!` when comparing type strings: 8
nullability-only rows measured two-sided — `WorkspaceMember.{colorScheme, locale, openRecordIn,
timeZone, uiScale}` and `MessageCampaign.name` where the reference says `String!`, plus
`WorkspaceMember.userId` (`UUID!` vs `UUID`) and `AgentChatThread.writerWorkspaceMemberIds`
(`[String]` vs `[String!]`). A blanket non-null on the TEXT and `Uuid` arms was measured and
rejected: `personId` is a nullable column on 3 of its 4 tables, and `name`, `state`, `status` are
nullable on 5 of 6, 1 of 3 and 1 of 6 respectively, so those rows need a per-object column
guarantee rather than one rule.

### Reproduce

```sh
PORT_ORIGIN=http://127.0.0.1:3016 RUN_DATE=2026-12-02-rich-type-shape \
  python3 rust/tools/api-surface-diff.py
```

Gates on this branch: `cargo fmt --all --check` clean, `cargo clippy -j 2 --workspace --all-targets
-- -D warnings` clean, `cargo build -j 2 -p nudge-server --tests` clean,
`bash rust/tools/test-workspace.sh` 2276 passed / 0 failed.

## The join-object `target` cluster, split by provenance (2026-12-02)

150 of the differ's 461 rows are the seven record-join types (`NoteTarget`, `TaskTarget`,
`Attachment`, `TimelineActivity`, `MessageThreadTarget`, `CalendarEventTarget`,
`AgentChatThreadTarget`) and their connections. They are two different problems printed side by
side, and each half is now measured with a live request behind it — not the introspection snapshot
alone, because the `port-only-field-probe` correction above showed that snapshot omits queryable
names.

### 77 rows are a port over-declaration — real work

`rust/tools/reference-target-relation-probe.py` →
`rust/parity/backend/reference-target-relations-2026-12-02.json`:

- **`target` is not queryable on the reference.** `query { noteTargets { edges { node { id target {
  __typename } } } } }` answers HTTP 200 with `Column "target" does not exist on "noteTarget"`,
  `code: BAD_USER_INPUT`. `joinTypesWithATargetField: []` across all seven types.
- **No aggregate over a bare `target` is declared either.** `connectionTypesWithTargetAggregate:
  []`: the reference's `NoteTargetConnection` declares `countEmptyTargetCompany`,
  `countEmptyTargetOpportunity`, `countEmptyTargetPerson` (and `countEmptyTargetProbe`, see below)
  with the matching `countNotEmpty*`, `countUniqueValues*`, `percentageEmpty*`, `percentageNotEmpty*`
  — never `countEmptyTarget`. The 70 `dto-field-extra` rows are exactly those five names over the 14
  Connection/GroupByConnection types.
- **The reference still models the relation.** Read-only SQL (`SELECT DISTINCT` over
  `core."fieldMetadata"` joined to `core."objectMetadata"`) returns `target | isSystem=false |
  MORPH_RELATION` for all seven join objects. The reference keeps the morph component in metadata
  and hides it at the API layer.

- **The reference still models the relation, and the discriminator is measured.** Read-only SQL over
  the fixture workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2` for `noteTargets`:

  | fieldMetadata row | `relationTargetObjectMetadataId` | `isSystemSideEffect` | type |
  | --- | --- | --- | --- |
  | `target` | **NULL** | true | MORPH_RELATION |
  | `targetCompany` | `104186ab-334c-4834-9f20-02fecd86a734` | true | MORPH_RELATION |
  | `targetPerson` | `28e267a8-4be9-43e4-9556-aa3fe4a6f171` | true | MORPH_RELATION |
  | `targetProbe` | `bbf1f80d-8042-4328-a986-8454ac75f6ee` | true | MORPH_RELATION |

  So the rule is not a per-object exception: upstream publishes a `MORPH_RELATION` field only when
  the row carries a concrete relation target — the parent polymorphic row has no target object, so
  it never becomes a GraphQL field. Upstream creates those per-child rows in
  `packages/twenty-server/src/engine/metadata-modules/object-metadata/utils/build-system-relation-flat-field-metadatas-for-object.util.ts:80`
  (`target${capitalize(nameSingular)}`). `isSystemSideEffect` is **not** the hiding flag — it is
  true on all four rows, and elsewhere it drives manifest-sync deletion inference
  (`twenty-server/src/database/commands/upgrade-version-command/2-21/…-backfill-system-field-is-system-side-effect.command.ts:35`).

The port publishes what the reference hides. The seven declarations are
`rust/crates/server/src/standard_objects/definitions.rs:1332`, `:3406`, `:5250`, `:10534`, `:11160`,
`:13269`, `:13867` (each `name: "target"`, `field_type: "MORPH_RELATION"`,
`label: "Related to"`), sitting next to `targetCompany`, `targetPerson`, `targetOpportunity` — seven
of each — which the reference does expose. The aggregate names are then generated by the generic
builder at `rust/crates/server/src/query/entry/schema.rs:254`.

One caution for whoever reads the group table: the `selection.rs:5958` line printed for the 7 bare
`target` rows is not a declaration. `line_for()` falls back to an indexed occurrence of the field
name (`rust/tools/api-surface-diff.py:620-630`), and the first hit for `target` is `recordSharing`'s
argument row. For `dto-field-extra`/`dto-field-missing` rows the file:line is a name match unless a
parsed declaration entry is available, so the definitions.rs lines above are the authoritative ones.

Open task: apply the measured rule where the port turns field metadata into API fields — publish a
`MORPH_RELATION` only when it has a concrete relation target object, which drops `target` and its
five aggregate names from the seven join types and their 14 connection types while the enumerated
`target<Child>` / `target<Child>Id` names stay. Pin it with a test that selects `target` on
`noteTargets` and asserts the reference wording — message `Column "target" does not exist on
"noteTarget"`, `code: BAD_USER_INPUT`, HTTP 200. Do not delete the `target` declarations in
`definitions.rs`: the row is what the per-child relations and the runner join on, and the reference
keeps it in metadata too.

### 61 rows are reference-workspace customization — not product surface

`targetProbe`, `targetProbeId` and their five aggregate names are 60 of the 133 `dto-field-missing`
rows over 10 connection types, plus `missing-op:probesGroupBy`. They come from data in the
reference's own workspace, not from Twenty:

- `core."objectMetadata"`: `probes`, `isSystem=false`, `isRemote=false`,
  `applicationId=a9a498ba-1890-4c8f-9899-fcbd305fe99d` — not the Standard application.
- `core."fieldMetadata"`: `targetProbe` (`MORPH_RELATION`, `isSystem=false`) on
  `agentChatThreadTargets`, `attachments`, `noteTargets`, `taskTargets`, `timelineActivities`.
- `targetProbe` occurs in 0 files under `twenty-v2.61.0/packages` (node_modules excluded), and the
  string `"Probe"` occurs in 0 `.ts` files there.

No lane implements them. The `op-missing` rows in the same cluster carry the same provenance, and
measured against the artifact they are the whole of two clusters: `core/Mutation | op-missing` is
**11 rows and all 11 are `*Probe*`** (`createProbe`, `createProbes`, `deleteProbe`, `deleteProbes`,
`destroyProbe`, `destroyProbes`, `mergeProbes`, `restoreProbe`, `restoreProbes`, `updateProbe`,
`updateProbes`), and `core/Query | op-missing` is **3 rows and all 3 are `probe`, `probes`,
`probesGroupBy`**. They are already annotated `data-derived` by the differ: record roots come from
each workspace's own object metadata, so the port would serve them if its fixture declared the
object. That makes **74 of the 461 rows reference-workspace data rather than missing product
surface** (60 dto + 14 op), leaving the `target` over-declaration as the only real work in this
cluster. What stays open beside it is ordinary surface those rows happen to sit next to —
`workspaceMemberId`, `targetCompanyId`, `targetOpportunityId`, `targetPersonId`, `messageId` as
connection-level FK-id scalars, owned by the core DTO scalar foreign-key lane.

Open task, for the instrument rather than the product: `rust/tools/api-surface-diff.py` should skip
reference objects whose `objectMetadata` row is `isSystem=false` **and** whose `applicationId` is
not the Standard application, so a fixture customization cannot be booked as missing product
surface. `isSystem=false` on its own is not a usable predicate — measured here, that filter matched
`companies` under the Standard application and produced 2,540 duplicated rows before `SELECT
DISTINCT` plus the application predicate fixed it. The edit goes in after `feature/meta-op-kind`
merges; that lane is editing the same file now.

## Argument surface + error contract (`feature/auth-error`, 2026-12-03)

Two instrument legs from the same script copy (`rust/tools/api-surface-diff.py` at this branch's base),
`OUT_DIR=/tmp/auth-error-surface`: before `api-surface-diff-2026-12-02-before.json` (captured 2026-12-02
23:15) vs after `api-surface-diff-2026-12-03-after.json` (captured 2026-12-03 00:10).

- `/metadata` args coverage 506/560 (90.4%) → 560/560 (100.0%).
- `arg-missing` 52 → 0 rows; `arg-required` 2 → 0 rows; total rows 465 → 413.
- `/metadata` ops stay 472/477 and that leg still reported `error battery: 8 cases differ` because it
  probes the port instance on `127.0.0.1:3000`, which runs a build from before this branch.
- Third leg `api-surface-diff-2026-12-03-after-mine.json` (captured 2026-12-03 00:15,
  `PORT_ORIGIN=http://127.0.0.1:3117`, an instance built from this branch against a scratch database):
  `error battery: 6 cases differ`, and the 11 metadata error rows
  (`null-in-non-null-variable:metadata` 7, `literal-in-variable-position:metadata` 4) are absent, as is the
  `missing-route:/auth/apps/client-metadata.json` row. That leg is not comparable on the route and
  operation counts (28 `route-missing`, 119 `op-extra`) because the scratch instance has no
  `NUDGE_FRONTEND_DIST` and a freshly signed-up workspace with no custom objects.

Registers this lane added: 49 operations / 52 arguments appended to `ARG_SPECS`
(`rust/crates/server/src/metadata/api/selection.rs:7431-7759`), the `objects` entry's `filter`/`paging`
requiredness flipped at `rust/crates/server/src/metadata/api/selection.rs:5168-5174`, declared defaults in
`ARG_DEFAULTS` (`rust/crates/server/src/metadata/api/selection.rs:7762`, read through
`argument_default` at `rust/crates/server/src/metadata/api/selection.rs:12324`), default-aware argument
validation plus the variable-definition scan at
`rust/crates/server/src/metadata/api/selection.rs:11915`, coercion errors carrying the reference's
extensions at `rust/crates/server/src/metadata/api/selection.rs:11815`, the execution-side default
fallback at `rust/crates/server/src/metadata/api/handlers.rs:3750-3757`, and the OAuth client-metadata
document at `rust/crates/server/src/auth/routes.rs:269-307`.

### Open tasks

1. **`arg-default` is now measured, and the registry leg reports 0 rows.** The differ parses
   `const ARG_DEFAULTS` the way it parses `ARG_SPECS` (`arg_default_entries` at
   `rust/tools/api-surface-diff.py:376`, wired at `:447-451`, compared at `:1368-1371`) since `d3928eaa`,
   and `api-surface-diff-2026-12-03-enumorder.json` reports `portMetadataRegistries.ARG_DEFAULTS: 10`
   (17 argument defaults) against 0 `arg-default` rows. Residual in the instrument itself: the test is
   one-directional — it fires only when the reference declares a default and the port has none, so a
   port-only default the reference does not have would not appear. Task: make it two-sided alongside the
   remaining `arg-order` comparison.
2. **13 of the 17 defaults are registry-level only.** `objects` and `fields` are port handlers that read
   `paging`/`filter` (`rust/crates/server/src/metadata/api/handlers.rs:3599-3642`), so their defaults
   change the wire answer — measured: a bare `fields` returns 10 edges and `paging:{first: 2}` returns 2
   on both sides. `agentRuns/limit`, `appKeyValue/scope`, `deleteAppKeyValue/scope`, the five
   `exportApplication/shouldInclude*`, `checkoutSession/requirePaymentMethod`,
   `createSubscriptionPaymentIntent/requirePaymentMethod`,
   `completeBookCallOnboardingStep/{hasBookedCall,isAutoSkipped}` and
   `skipSyncEmailOnboardingStep/isAutoSkipped` have no handler in `handlers.rs`; they resolve through the
   stub table (`rust/crates/server/src/metadata/api/service.rs:11627`) whose responder
   (`rust/crates/server/src/metadata/api/service.rs:11631`) returns a shape-derived constant and ignores
   arguments entirely. Task: give those roots real resolvers before claiming their defaults take effect.
3. **`ARG_SPECS` is keyed by operation name only, so a mutation root answers in query position.**
   Measured 2026-12-03: `query { destroyView }` — the reference answers
   `Cannot query field "destroyView" on type "Query". Did you mean "getView"?` while the port answers
   `Field "destroyView" argument "id" of type "String!" is required, but it was not provided.` The
   operation-kind split lives in `ROOT_FIELDS` / `TYPE_REGISTRY`
   (`rust/crates/server/src/metadata/api/selection.rs`), which this lane may not edit. Task: make the
   validated-root lookup kind-aware so query/mutation placement is checked before argument validation.
4. **A declared object type missing from `OBJECT_FIELD_TYPES` hides the leaf rule.** Measured 2026-12-03:
   `query { getRole(id: "...", bogus: 1) }` — the reference emits two errors (the missing selection set
   `Field "getRole" of type "Role!" must have a selection of subfields. Did you mean "getRole { ... }"?`
   plus `Unknown argument "bogus" on field "Query.getRole".`), the port emits only the second. Task: add
   `Role` (and re-check the other 48 ops registered by this lane) to `OBJECT_FIELD_TYPES`
   (`rust/crates/server/src/metadata/api/selection.rs`, the table the leaf rule reads).
5. **18 core-plane (`/graphql`) error rows are outside this lane's files.**
   `missing-required-argument:core` and the two `page-layout-*-bad-payload:core` cases: the port answers
   `"{name} is required"` (`rust/crates/server/src/query/entry/graphql.rs:3398` and
   `rust/crates/server/src/query/entry/graphql.rs:3406`) where the reference answers
   `Missing required argument: "id" (UUID)` with `subCode: INVALID_QUERY_INPUT`,
   `userFriendlyMessage: "An error occurred."` and no `data`.
   `unknown-field-under-connection-node:core`: the port answers
   `BAD_USER_INPUT` + `subCode: UNKNOWN_COLUMN` from
   `rust/crates/server/src/query/repository/mod.rs:70-71` and
   `rust/crates/server/src/query/runner/mod.rs:179-180` where the reference answers a plain validation
   error with an empty extension set. `undeclared-variable:core` and
   `anonymous-subscription-introspection:core`: the reference's parse/validation layer wins
   (`Cannot query field "findManyPeople" on type "Query".` and
   `Schema is not configured to execute subscription operation.`) before the port's own checks run.
6. **The `introspection` row.** The reference serves `__schema`/`__type` on `/metadata` to an
   authenticated caller (730 types measured 2026-12-02) while the port refuses both roots there; core
   keeps its own `__schema` branch at `rust/crates/server/src/query/entry/graphql.rs:4962`. Closing this
   needs introspection wired into the `/metadata` schema surface, which is not a registry edit.
7. **5 metadata `op-missing` rows** (ops 472/477) need `ROOT_FIELDS` / `TYPE_REGISTRY` / `STUB_ROOTS`
   changes, which this lane is not allowed to touch.
8. **`union-unvalidated` (2) and `union-absent` (1)** stay with the rich-type-shape work: they are union
   declarations, not arguments.

### Reproduce

```sh
python3 rust/tools/reference-target-relation-probe.py
python3 rust/tools/reference-subscription-probe.py
```

Both need a live reference token file (`REF_TOKEN_FILE`, default `/tmp/sub-ref-token.json`) minted
through `renewToken(appToken:)` on `/metadata`; neither script stores credential values in the
artifact, and neither sends a mutation.

```sh
# registers + validation legs, measured against the running fixture instance
REF_TOKEN_FILE=/tmp/auth-error-ref-token.json PORT_TOKEN_FILE=/tmp/auth-error-port-token.json \
  OUT_DIR=/tmp/auth-error-surface RUN_DATE=2026-12-03 \
  UI_PARITY_MD=/tmp/auth-error-surface/UI_PARITY-after.md python3 rust/tools/api-surface-diff.py

# error-contract legs, measured against an instance built from this branch
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/auth-error-ref-token.json
# boot this branch's binary against a scratch database, then /auth/sign-up for a workspace token
CARGO_TARGET_DIR=/tmp/nudge-auth-error-target cargo build -j 2 -p nudge-server --bin nudge-server
PORT_ORIGIN=http://127.0.0.1:3117 PORT_TOKEN_FILE=/tmp/auth-error-mine-token.json \
  OUT_DIR=/tmp/auth-error-surface RUN_DATE=2026-12-03-after-mine python3 rust/tools/api-surface-diff.py
```

## Response envelope — writers, framing, entity tags, origin reflection (measured 2026-12-03, main working tree)

Instrument: `rust/tools/measure-cors-fallback.py`, 55 legs (47 plain + 8 conditional, 9 legs authenticated
with an origin-matched token on each side). Artifacts:
`rust/parity/backend/cors-envelope-2026-12-03h.json` (instance built before the framing layer) and
`rust/parity/backend/cors-envelope-2026-12-03i.json` + `cors-envelope-2026-12-03i.txt` (instance with it).
Both sides run the same fixture workspace: reference `http://127.0.0.1:3001`, port `http://127.0.0.1:3000`.

Recounted from the two JSON files, over the same 55 legs, h → i:

| field | h | i |
| --- | --- | --- |
| `transfer-encoding` | 12 | 0 |
| `content-length` | 28 | 9 |
| `etag` | 4 | 4 |
| `body` | 4 | 4 |
| `status` | 1 | 1 |
| `header-order` | 50 | 50 |
| substantive (`summary` minus `header-order`/`x-powered-by`) | 28 | 9 |

`matching: 5 / diverging: 50` is unchanged because 50 of the 55 legs are only `header-order` rows on both
sides (open task 1).

### The reference has two writers and the wire says which one ran

Twenty 2.61.0 runs on Express, and the envelope depends on which call wrote the response:

| writer | call shape in the reference | `content-type` | `content-length` | `transfer-encoding` | `etag` |
| --- | --- | --- | --- | --- | --- |
| raw | `res.write(...)` + `res.end()` — the `graphql-http` handler on `/graphql`, the Apollo handler on `/metadata` | `application/json` | absent | `chunked` | absent |
| framework | `res.json(...)` / `res.end(string)` — Nest controllers, `express.static`, the body parser | `application/json; charset=utf-8` | present | absent | `W/"<hex length>-<base64 sha1>"` unless the handler already wrote one |

The discriminator that survives inside this stack: a **bare `application/json`** content-type can only come
from a raw writer — Nest's `Json` serializer and `express.send` always append `; charset=utf-8`. Measured on
artifact `i`: `POST /graphql` credential-less is bare + chunked + no length + no tag on both sides; `GET
/healthz` is charset + declared length + `W/"…"` tag on both sides.

Conditional legs (`If-None-Match`, 8 of them) agree on `status` 304 and on the payload headers being absent;
the only rows they carry are `header-order`.

### Framing rules that decide what reaches the wire (pinned axum 0.7.9 / hyper 1.13.0)

- `RouteFuture::poll` (axum-0.7.9 `src/routing/route.rs:186-200`) runs **after** every router layer:
  `set_content_length(res.size_hint(), res.headers_mut())` stamps a length the layer cannot remove afterwards
  (it returns early when the header exists, writes `"0"` for an exact-zero body, nothing for an unknown
  hint), then `if *this.strip_body { *res.body_mut() = Body::empty() }` for HEAD (`method_routing.rs:1128`).
  So an outer layer suppresses the length only by handing back a body whose `size_hint().exact()` is `None`.
- `Body::from_stream` uses axum-core's private `StreamBody`, which never overrides `size_hint`/`is_end_stream`
  and therefore always reports `(0, None)` — an unmeasurable body the transport must chunk
  (`streamed_without_length`, `rust/crates/server/src/routes/json_framing.rs:40`). `http_body_util::StreamBody`
  is a different type whose hint follows the stream's item count, so it cannot be used for this; `with_hint`
  does not exist in http-body-util 0.1.5.
- hyper derives the framing from `body.is_end_stream()` and `size_hint().exact()`
  (hyper-1.13.0 `src/proto/h1/dispatch.rs:386` → `src/proto/h1/role.rs`): unknown → `transfer-encoding:
  chunked` when the version is HTTP/1.1 and `can_chunked`, else close-delimited; `None`/`Known(0)` → an
  implicit `content-length: 0` only when `can_have_implicit_zero_content_length`; `Known(n)` → that length
  when `can_have_content_length`.
- **An explicit `content-length` written by the application is dropped** when the body reports
  `is_end_stream()` and the request is not HEAD (`role.rs` header loop `continue`s). That is why a 204
  preflight can declare zero only with a body that reports exact-0-but-not-finished:
  `declared_empty_body` (`json_framing.rs:44-68`) used at `rust/crates/server/src/routes/cors.rs:63`, pinned
  by the two body-shape assertions at `cors.rs:219-227`. Explicit lengths do survive for HEAD, which is how
  the static-asset HEAD legs keep theirs.
- `can_chunked` is false for HEAD, CONNECT 2xx, 1xx, 204 and 304, so a HEAD refusal carries neither a
  declared length nor an encoding (`json_framing.rs:36`, pinned by
  `a_head_leg_on_a_raw_plane_declares_neither_length_nor_encoding`).
- The reference compresses none of these legs: with `accept-encoding: gzip, br`, `GET /healthz`,
  `GET /client-config` and `POST /metadata` return no `content-encoding` on either side (measured 2026-12-03),
  so the `tower-http` `compression-br`/`compression-gzip` features are dropped from
  `rust/crates/server/Cargo.toml` (`http-body = "1"` at `:42`, `tower` moved from dev to runtime at `:64`).

### Registers

- origin reflection, preflight, `vary`: `rust/crates/server/src/routes/cors.rs:21` (reflected prefixes
  `/graphql`, `/metadata`), `:22` (`GET,HEAD,PUT,PATCH,POST,DELETE`), `:23` (`WWW-Authenticate`), `:26-56`
  (per-leg headers), `:58-91` (preflight), `:93-104` (`vary` merge that keeps a handler's `accept-encoding`
  token behind `Origin`).
- charset: `rust/crates/server/src/routes/json_charset.rs:8-9` (the two content-types), `:11` (bare-content-type
  keep list), `:20-35` (framework writer gains the parameter).
- entity tags: `rust/crates/server/src/routes/json_etag.rs:18` (`/graphql`, `/metadata` stay untagged), `:19`
  (4 MiB tagging cap), `:57` (taggability), `:84` (`W/"hex(len)-base64(sha1)"`), `:92` (conditional request
  matching), `:108` (opaque tag).
- framing: `rust/crates/server/src/routes/json_framing.rs:20-21` (bare JSON, raw planes), `:23-38` (the layer),
  `:40-42` (`streamed_without_length`), `:44-68` (`declared_empty_body` / `DeclaredEmpty`), `:70-86`
  (`written_by_raw_transport`: 204/304 never, bare content-type always, no content-type only for an
  exact-zero body on a raw plane), `:88-92` (`on_raw_plane`).
- `x-powered-by: Express`: `rust/crates/server/src/routes/server_signature.rs:8-17`.
- layer order (applied inside-out, so the outermost is listed last):
  `rust/crates/server/src/routes/mod.rs:77-81` — charset → etag → framing → cors → signature. cors sits
  outside framing, so an OPTIONS leg returns at `cors.rs:27` and never reaches the framing layer.
- unmatched paths: `routes/mod.rs:30` (`/app /auth /file /graphql /metadata /rest`), `:103-121` (shell for a
  non-API GET/HEAD, the Nest 404 envelope otherwise), `:124-130` (prefix boundary so `/restaurants` is not
  `/rest`).
- core GraphQL plane: `query/entry/graphql.rs:92-93` (the two content-type constants), `:95-97` (`any(...)`
  so one handler owns every method), `:99-105` (GET/HEAD go to the read path, other methods are rewritten to
  POST), `:107-113` (query-string extraction), `:182` (the auth-guard refusal is written as a transport leg:
  bare JSON, streamed), `:423-430` (`error_response` / `transport_refusal_response`), `:439-465`
  (`error_response_with`, the single payload writer that takes the content-type).
- metadata plane: `metadata/api.rs:70-71` (bare JSON, `allow: GET, POST`), `:108-118` (`any(unsupported_method)
  .get(...).post(...).head(...)` plus `fallback(unrouted_path)`), `:120-128` (query-less GET refusal),
  `:130-142` (`GraphQL only supports GET and POST requests.` with the `allow` set), `:144-146` (404 with no
  body and no content-type), `:866` (the payload writer), `:875-880`, `:882-893` (accept-side negotiation).
  `metadata/api/graphql.rs:157` treats an explicit `variables: null` as absent.
- auth refusal body key order: `auth/error.rs:104-108` and `:114-118` — `statusCode`, `messages`, `error`.
- health: `routes/health.rs:12-13` (`no-cache, no-store, must-revalidate`), `:23-31`.
- static shell/assets: `routes/frontend_assets.rs:42-46` (range plans), `:78` (a HEAD shell leg streams an
  empty unmeasurable body), `:85` + `:205` (`etag: <size-hex>-<mtime-hex>`, the `express.send` shape),
  `:175-203` (`set_shell_headers`, length only for a GET), `:94/:107/:126` (whole / partial / unsatisfiable
  branches, all declaring their length as `express` does).
- REST guard refusal: `query/entry/rest.rs:276` — the local `auth_failure` re-encoder is gone, so the refusal
  comes from `AuthError::into_response` and carries the auth layer's key order.

### Content-type dispatch, measured two-sided (2026-12-03)

New instrument `rust/tools/measure-content-type-dispatch.py`, artifact
`rust/parity/backend/content-type-dispatch-2026-12-03.json`: 12 legs (6 per plane), **5 matching, 7
diverging**. Credential-less, so the core plane's answer is the guard refusal.

| request | reference | port |
| --- | --- | --- |
| `POST /graphql`, no content-type, `{"query":"{__typename}"}` | 200 bare JSON, chunked, `Authentication required` | same |
| `POST /graphql`, `application/json`, empty body | 200 bare JSON, chunked, same refusal | same |
| `POST /graphql`, `application/json`, `{` | **400** `application/json; charset=utf-8`, `content-length: 122`, `etag W/"7a-/N2fvWWrahpz7QZkVEFOEuR+u4k"`, body `{"message":"Expected property name or '}' in JSON at position 1 (line 1 column 2)","error":"Bad Request","statusCode":400}` | 200 bare JSON, chunked, auth refusal |
| `POST /graphql`, `text/plain`, `query=…` | 200 bare JSON, chunked, auth refusal | same |
| `POST /graphql`, `application/graphql-response+json` | 200 bare JSON, chunked, auth refusal | same |
| `POST /graphql`, `application/x-www-form-urlencoded` | 200 bare JSON, chunked, auth refusal | same |
| `POST /metadata`, no content-type | **415**, no content-type, no length, `transfer-encoding: chunked`, empty body | 200 charset, `content-length: 31`, `{"data":{"__typename":"Query"}}` |
| `POST /metadata`, `text/plain` | **415**, same shape | 200 charset, 117 bytes, `POST body missing, invalid, or not JSON.` |
| `POST /metadata`, `application/graphql-response+json` | **415**, same shape | 200 charset, 31 bytes, data |
| `POST /metadata`, `application/json`, empty body | **400** charset, `content-length: 195`, `{"errors":[{"message":"POST body sent invalid JSON.","extensions":{"code":"BAD_REQUEST","originalError":{"name":"SyntaxError","message":"Unexpected end of JSON input, \"\" is not valid JSON"}}}]}`, no tag | 200 charset, 117 bytes, `GRAPHQL_VALIDATION_FAILED` wording |
| `POST /metadata`, `application/json`, `{` | **400** charset, `content-length: 122`, the Nest envelope, `etag W/"7a-…"` | 200 charset, 117 bytes, validation wording |
| `POST /metadata`, `application/x-www-form-urlencoded`, `query={__typename}` | 200 charset, `content-length: 31`, `{"data":{"__typename":"Query"}}` | 200 charset, 117 bytes, validation wording |

Two mechanisms are visible here: the reference's body parsers accept only `application/json` and
`application/x-www-form-urlencoded` on `/metadata` (everything else is a 415 written by a raw writer, with a
`transfer-encoding: chunked` empty body), and a document that cannot be JSON-decoded is answered by the
**framework** writer — charset, declared length, and the Nest `Bad Request` envelope, with the ETag coming
from the framework path. On the core plane the JSON body parser runs **before** the auth guard, so a
malformed document never reaches `Authentication required`.

### Open tasks

1. **`header-order` on 50/55 legs.** The reference puts `vary` first (its CORS middleware runs before the
   router writes payload headers); the port emits `content-type` first and `vary` last. `http::HeaderMap`
   iterates internal slot order, not insertion order
   (`routes/cors.rs:44-54`, `routes/json_charset.rs:34`), so no layering change fixes it. Task: decide
   whether the JSON planes carry an insertion-ordered header map into the hyper writer, or whether this stays
   a documented residual.
2. **The 9 remaining `content-length` rows are payload rows, not framing rows.** Four are the shell document
   (`GET /api/nope`, `GET /assets/missing.js`, `GET /people`, `GET /some/deep/route`: 6,286 vs 103,235), two
   are `/client-config` (1,936 vs 2,382), two are `/rest/people?limit=1` (957 vs 1,017 plus its tag), one is
   the authed `POST /graphql` parse refusal (103 vs 149). The chunking itself is measured clean:
   `transfer-encoding` is 0/55.
3. **Shell document length 6,286 vs 103,235** — `routes/frontend_assets.rs:175-203` serves the trunk bundle;
   the reference inlines its Vite build. Task: capture the rendered DOM of both shells (not the byte length)
   and record which nodes are missing before treating this as an envelope row.
4. **`GET /client-config` 1,936 vs 2,382 (+ `etag`, + `body`)** — `routes/discovery/mod.rs:37`. Both documents
   open identically (`appVersion`, `billing.trialPeriods`). Task: diff the key sets; the expected cause is
   instance-derived feature-flag values, not the writer.
5. **`HEAD /rest/people?limit=1` answers 405 where the reference answers 200 with the GET's
   `content-length: 1017` and `etag`.** `any(rest_endpoint)` (`query/entry/rest.rs:76-77`) forwards HEAD into
   the method match whose catch-all (`:860`) returns `METHOD_NOT_ALLOWED`. Task: treat HEAD as GET on REST
   collection and item legs — same validators, same length and tag, empty body — while keeping
   `json_framing.rs:36` so the streamed shell HEAD legs stay length-free.
6. **`/metadata` content-type dispatch (3 × 415, 2 × 400, 1 × urlencoded).** Task: in
   `metadata/api.rs:148-174` read the request content-type before `to_bytes` (`:150`) and accept only
   `application/json` and `application/x-www-form-urlencoded` — anything else answers 415 with no
   content-type and an empty body (the framing layer already streams an exact-zero body on a raw plane,
   `json_framing.rs:84`), and `application/x-www-form-urlencoded` must be decoded into
   `{query, variables, operationName}` so the urlencoded leg returns data as the reference does. Then replace
   the single `POST body missing, invalid, or not JSON.` refusal (`metadata/api.rs:162-172`, status 200 today)
   with the two measured envelopes: 400 `POST body sent invalid JSON.` + `BAD_REQUEST` +
   `originalError{name:"SyntaxError", …}` for an undecodable-but-present body, and the Nest `Bad Request`
   envelope (charset + `content-length: 122` + `W/"7a-…"`) for a JSON parse failure. The sibling refusal at
   `metadata/api.rs:152-159` (`Request body was too large or could not be read.`) is also answered at 200 and
   has no two-sided capture yet.
7. **Core plane: JSON body parsing runs before the auth guard.** `query/entry/graphql.rs:182` writes the
   transport refusal for a leg the reference answers with the framework 400 envelope. Task: decode the JSON
   body first and, on failure, emit the Nest envelope as a framework leg — the same 122-byte document the
   metadata plane produces.
8. **`POST /graphql` (authed, unparseable document) 103 vs 149 bytes.** Reference
   `Syntax Error: Expected Name, found <EOF>.` with `locations:[{line:1,column:8}]`; port
   `Syntax Error: Unexpected <EOF>.` with no `locations`. Task: parser wording plus `locations` emission on
   the core plane; `locations` is `Option<Box<Value>>` in the error type, so the shape already exists.
9. **The 4 MiB tagging cap has no wire counterpart yet.** `json_etag.rs:19` refuses to tag a body the layer
   will not buffer, but the largest JSON leg in either artifact is 2,382 bytes. Task: capture a >4 MiB
   framework-writer leg (a wide `select` on `findManyPeople`) on both sides before treating the cap as parity.
10. **The role-denied REST leg is still uncaptured.** `auth/error.rs:104-108` now writes
    `statusCode, messages, error` — the order measured credential-less on the guard refusal — but the
    reference's non-admin REST 403 has not been captured, so the controller-level shape is unproven. Task: a
    restricted-role token on both planes, then re-measure `query/entry/rest.rs:276`.
11. **`x-powered-by` is written on every leg** (`routes/server_signature.rs:11-17`) while the reference writes
    it only where Express does. The differ filters the name, so the count is invisible in the tally. Task:
    either drop the filter and count it, or scope the layer to the planes that carry it.

### Reproduce

```sh
# both instances serve the same fixture workspace; tokens are /tmp handles, mode 0600
python3 rust/tools/measure-cors-fallback.py \
  --reference http://127.0.0.1:3001 --port http://127.0.0.1:3000 \
  --reference-token /tmp/envi-ref-token.json --port-token /tmp/envi-port-token.json \
  --json rust/parity/backend/cors-envelope-2026-12-03i.json

python3 rust/tools/measure-content-type-dispatch.py \
  --reference http://127.0.0.1:3001 --port http://127.0.0.1:3000 \
  --json rust/parity/backend/content-type-dispatch-2026-12-03.json
```

The port instance is built with `CARGO_TARGET_DIR=/tmp/nudge-target-envelope` and started against
`/tmp/nudge-server.env` with `NUDGE_FRONTEND_DIST` set (the static-shell legs answer 404 without it). The
framing layer's own legs are pinned in `rust/crates/server/src/routes/json_framing.rs:94-270` (the four
wire legs at `:174`, `:206`, `:218`, `:237`), the preflight body shape in `routes/cors.rs:106-267` (the
`size_hint`/`is_end_stream` pins at `:219-225`), the HEAD shell/asset split in `routes/frontend_assets.rs`.

### Gate verdict for this slice (2026-12-03)

The canonical three-leg gate ran on `main` with the working tree carrying these commits:
`cargo fmt --all --check` → `fmt_rc=0`; `cargo clippy -j 2 --workspace --all-targets -- -D warnings` →
`clippy_rc=0` (`/tmp/envelope-gate-fmtclippy.log`); `bash rust/tools/test-workspace.sh` → `gate_rc=0`
with **2,671 passed / 0 failed across 12 test targets** (`/tmp/envelope-gate-harness.log`, isolated
database `nudge_workspace_test_26865`, isolated redis 6386, metadata redis `redis://127.0.0.1:6380/15`).
What the harness leg covers here is the pinning, not the wire: the envelope claims in this section are
the two-sided captures in `rust/parity/backend/cors-envelope-2026-12-03{h,i}.json`, and the 11 open rows
above stay open until each has its own capture.

The re-measure lane's artifacts and four collectors landed alongside as `a1b68862`; that branch must not
be merged wholesale because its `rust/UI_PARITY.md` is a 413-byte generated stub where this file is the
hand-written ledger — see `rust/parity/backend/re-measure-2026-12-03.md`, "Owed after this capture".

## Batch G gate verdict (2026-12-03, tree `986006b0`)

Two commits over the pushed tip `bfb4a5e2`. `cd9545e1` merges `feature/arg-order`: `PageLayoutTabLayoutMode`
gains `CANVAS` in the reference's declared position (`crates/server/src/metadata/api/selection.rs:7807-7810`),
the pin `the_enum_value_registries_keep_the_reference_value_declaration_order` now compares the whole
`ENUM_VALUES` registry against the reference introspection sequence, and the lane's reference-order capture
(deprecated values included) plus its post-CANVAS measurement came with it. `986006b0` cherry-picks `d78ce011`:
the two `skipNameField` hazards the probe id seed could have introduced, pinned as assertions in
`crates/server/src/metadata/api/service.rs`. The whole delta over `bfb4a5e2` is five files — `FEATURE-PARITY.md`,
`selection.rs`, `service.rs` and the two `api-surface-diff-2026-12-03-canvas` artifacts — no route file, no
envelope file, no frontend file.

Canonical gate on the merged tree, no `.rs` edits left in the working tree:

| leg | result |
|---|---|
| `cargo fmt --all --check` | `fmt_rc=0` |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `clippy_rc=0` (`/tmp/batchg-clippy.log`) |
| `bash rust/tools/test-workspace.sh` | `harness_rc=0` (`/tmp/batchg-harness.log`) |

**2,674 passed / 0 failed** across 11 targets (8 unittest, 1 integration, 2 doc) on isolated database
`nudge_workspace_test_36113`, isolated redis 6386, metadata redis `redis://127.0.0.1:6380/15`.
`tests/live_reference.rs` stays `1 ignored` — it needs `PARITY_TOKEN` and the live reference, so the harness
proves the pins and not the wire. The three new pins executed rather than merely compiled: harness log
`:1376` (the enum-order registry pin), `:1395` and `:1396` (the two `skipNameField` / re-seed pins).

Measured effect on the API surface — `rust/parity/backend/api-surface-diff-2026-12-03-canvas.json`, port on
`:3024` against the read-only reference on `:3001`: **155 rows / 66 groups**, against 163 / 66 in the
`da1faacb` re-measure. By kind: `dto-field-missing` 50, `route-missing` 39, `route-extra` 39,
`dto-field-type` 15, `op-extra` 6, `error-message` 2, `union-unvalidated` 2, `union-absent` 1,
`introspection` 1. The enum leg closes on both planes — `coverage.enumValues.metadata` is
`{compared: 110, referenceDeclared: 110, valueOrderMatches: 110, valueOrderDiffers: 0, rowsEmitted: 0}` and
core is `21/21` — so the surviving `enum-value-missing` row (1 → 0) is gone.

Nine rows left the ledger and one arrived, and **none of them is this batch's code**: the REST families moved
`route-missing` 47 → 39, `route-extra` 38 → 39, `rest.portDeclared` 86 → 95, `rest.probed` 63 → 58. That is the
`crates/server/src/routes/rest_clusters*` module — 0 files at the re-measure base `da1faacb`, 4 at this HEAD,
landed as `c68567f5` for #161 — which the older base did not carry. The −8 must not be read as route work
closed in batch G; the row identity moved, the denominators (reference 93) did not.

One part of that sentence was wrong and is corrected here. The two same-instrument captures disagree on the REST
leg by more than the base: the envelope-tip run (`bfb4a5e2`, port `:3062`) reports `portDeclared 104 / probed 67`
and carries five `route-extra` rows the merged-tree run does not — `/metadata/nope`, `/nope`, `/people`, `/rest/`,
`/shell`. Those are not routes the app registers. `collect_port_routes` (`rust/tools/api-surface-diff.py:2331-2358`)
scans every `.rs` under the server crate for `.route("…")` and never stops at the `#[cfg(test)]` boundary, so it
harvests the routers that the envelope slice's framing tests build for themselves. Each of the five rows points
below its file's own `#[cfg(test)]` line: `routes/json_framing.rs:152` (marker at 94), `routes/server_signature.rs:32`
(19), `routes/cors.rs:120` (106), `routes/json_charset.rs:59` (39), `routes/json_etag.rs:189` (117). Re-running the
collector logic over this HEAD both ways gives **104 declared path keys with the test modules included, 92 with them
skipped — 12 phantom keys** (`/`, `/graphql/nope`, `/metadata/nope`, `/nope`, `/people`, `/rest`, `/rest/`,
`/rest/companies`, `/rest/people`, `/shell`, plus `/graphql` and `/metadata`, which collide with real registrations
and so stay invisible in the row set). Consequence: the `route-extra` count in every capture taken after the envelope
slice (`661767e6`/`bfb4a5e2`) is inflated, and `rest.probed`/`portDeclared` are not comparable to a pre-envelope base.
The 8-row `route-missing` movement attributed above still stands — those are real registrations — but the +1 in
`route-extra` and the declared/probed deltas are instrument noise, not port surface.

Carried open into the next wave, nothing closed by this stamp: #183 (the 50 `core/dto` aggregate rows over the
five inverse morph connections), #149 (the 15 `enum-flattened-to-string` rows), #140 (only the deprecation half
remains — the reference marks `CANVAS` deprecated with "Use VERTICAL_LIST with TAB_VIEWPORT widget height
behavior." and the registry has no per-value `isDeprecated`), #182 (the differ's REST leg is still
credential-less at `rust/tools/api-surface-diff.py:2210`, still drops any path containing `*` at
`:2347-2348`, and — third defect, measured above — still harvests `.route()` from `#[cfg(test)]` modules at
`:2331-2358`, so 39+39 is a lower bound and not a census) and #145 (the capture above was built from the merged
tree by the lane; a differ run on the pushed main tip is owed before these numbers are quoted as main's). The
two `error-message` rows are the expired-token pair described in the envelope section above.

## Batch H gate verdict (2026-12-03, tree `c49c71d8`)

Four lanes merged with zero conflicts: `f078ea03` `feature/enum-dep` (the `ENUM_VALUE_DEPRECATIONS` registry,
`enum_value_deprecation` / `enum_values_view` / `enum_value_projection`, the `CANVAS` value already listed by
batch G), `2d8ba65c` `feature/enum-select` (`declared_enum_type` and the `FieldMetadataType::Select` arm in
`query/entry/graphql.rs:4007`/`:4865`, plus the round-trip pin at `:10005`), `d1548b51` `feature/relation-aggs`
(the fixture promotion in `tools/seed-parity-fixture.py:155-218` and the morph-child pin in
`query/entry/schema.rs:2975`), `39050bbc` `feature/differ-rest` (docs). `c49c71d8` then teaches
`tools/api-surface-diff.py` to parse `ENUM_VALUE_DEPRECATIONS` and compare deprecation two-sided.

Canonical gate on the merged tree:

| leg | result |
|---|---|
| `cargo fmt --all --check` | `FMT_RC=0` |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `CLIPPY_RC=0`, `ERR_LINES=0`; genuine, the log shows `Checking nudge-server` before `Finished in 9.44s` |
| `bash rust/tools/test-workspace.sh` | `HARNESS_RC=0` (`/tmp/h-harness2.txt`, verdict `/tmp/h-gate3.txt`) |

**2,679 passed / 0 failed** across 11 `test result:` legs on isolated database `nudge_workspace_test_86206` with
metadata redis `redis://127.0.0.1:6380/15`. The first harness attempt was red — `HARNESS_RC=101`, 691 pass /
9 fail — and every one of the nine sat in `nudge-front-ui --lib` reading its fixtures through
`CARGO_MANIFEST_DIR`, which was baked to the deleted `.worktrees/arg-order` path (`STALE_PATH_LINES=7`,
`cannot read fixture …/.worktrees/arg-order/…`). The fixture files exist on main. `touch
crates/front-ui/src/lib.rs` recompiled the crate: 171 passed / 0 failed. No assertion was changed and no case was
dropped; the red was a stale build artifact, and `STALE_PATH_LINES=0` in the green run proves the path is gone.

Re-measure on the main tip, port instance on `:3021` with `NUDGE_FRONTEND_DIST`, reference `:3001` read-only,
`sh rust/tools/differ-fidelity-run.sh`:

| run | artifact | rows | groups/surfaces |
|---|---|---|---|
| batch G (`986006b0`) | `api-surface-diff-2026-12-03-canvas.json` | 155 | 66 |
| batch H, fixture before the promote step | `api-surface-diff-2026-12-03-batchH.json` | 149 | 63 |
| batch H, fixture after the promote step | `api-surface-diff-2026-12-03-batchH-seeded.json` | 99 | 7 surfaces (rest 78, core 20, metadata 9, port 1 by kind below) |

Identity diff by `surface|kind|case` between the two batch-H captures: **50 removed, 0 added**, all of them
`core/dto` `…TargetProbe` `dto-field-missing` (`countEmpty`/`countNotEmpty`/`countUniqueValues`/`percentageEmpty`/
`percentageNotEmpty` over the ten `Target`/`GroupBy` connections). That closes #183 with the two-sided capture the
rule asks for — same tree, same binary (`rust/target/debug/nudge-server`, built 07:07:34 after the merges landed at
07:06:38), only the stored shape of the seeded inverse changed (`RELATION` → `MORPH_RELATION` with the object's own
`target` head `morphId`, verified `MORPH_RELATION|5` before the measuring instance started). The measuring instance
is started after the promote so no metadata cache from the pre-promote shape survives. Recipe: `/tmp/reseed-and-measure.sh`
— seed pinned to workspace `225e7928-607e-438c-b6c2-950a7b675206` against a throwaway instance on `:3022`, stop it,
then `differ-fidelity-run.sh` on a fresh one. `differ-fidelity-run.sh` does not run the seeder, so a bare run scores
this family as 50 rows; that is why the pre-seed number is kept as its own artifact.

Movement against batch G: −15 `dto-field-type` (the 15 Select fields now carry their enum type name, wrapper and
leaf kind — 15/15 chain matches in `rust/parity/backend/enum-select-2026-12-03/verdict-table.md`), −50
`core/dto` aggregate rows (#183 above), −1 `enum-value-missing` already banked in batch G, and **+9 error rows that
were previously invisible**. The authenticated/error legs landed with `feature/differ-rest` (#182) reach probes the
credential-less leg never made, so 149 → 99 is not "56 rows of product work": the family now readable is
`metadata/error` 6 and `core/error` 5.

The enum leg is now two-sided on deprecation: `metadata 110/110 same order, 0 rows (+0 deprecation rows on 1
deprecated value(s))` and `core 21/21 same order, 0 rows (+0 deprecation rows on 0 deprecated value(s))`. Before
`c49c71d8` the same reference value emitted `enum-value-deprecated` + `enum-value-deprecation-reason` because the
port side could not be read at all. #140's deprecation half is measurable; #184's measurement half is satisfied and
its code half is not — see the residual below. #145 is satisfied by this capture (a differ run on the pushed main
tip, not a lane base).

Carried open by this stamp, none of it closed here:

- **11 expired-token error rows** (`metadata/error` 6, `core/error` 5) at `rust/crates/server/src/metadata/api/errors.rs:16`,
  `:67`, `:151`. With an expired token the reference's `/metadata` plane carries no GraphQL extensions at all
  (`code null`, `subCode null`, `userFriendlyMessage null`, `message ""`, `hasData true`) while the port answers
  `UNAUTHENTICATED` + `subCode UNAUTHENTICATED` + the auth string; on `/graphql` the reference reports
  `GRAPHQL_VALIDATION_FAILED` / `Cannot query field "findManyPeople" on type "Query"` (extensionKeys `["code"]`)
  where the port reports the auth failure, i.e. the reference validates the document before it authenticates.
- **39 `route-missing` + 39 `route-extra`** on the REST leg, plus the `catchAllCoveredMissing` list the authenticated
  leg now emits (`/rest/ai-front-components/drafts/:draftId` and siblings, `probed: false`).
- **6 `op-extra`, 2 `union-unvalidated`, 1 `union-absent`, 1 `introspection`** unchanged from batch G.
- **#184 code half:** the port's deprecation registry still has no serving caller. `enum_values_view`
  (`metadata/api/selection.rs:11727`) and `enum_value_projection` (`:11735`) are reached only from the tests at
  `:14092`, `:14099`, `:14103`, `:14107`, `:14120`, `:14128`; the did-you-mean path (`:11750`) and every live
  responder still go through `enum_values_of` (`:11712`), so the wire cannot show `isDeprecated`/`deprecationReason`
  and this parity is currently source-level on the port half. The reference half is a live introspection capture.

## FE stub routes: `/workflows`, `/workflow/:id`, `/agents`, `/agent/:id` (2026-12-03, branch `feature/fe-stub-pages`, worktree `.worktrees/fe-stub-pages`)

Four of the twenty `StubPage` mounts named in the table above are now real pages. Everything claimed
here was measured from two sides on 2026-12-03 (reference `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`,
port `127.0.0.1:3077`, both color schemes); the artifacts are under
`rust/parity/frontend/workflows/` and `rust/parity/frontend/agents/` and the exact re-run commands are
in `rust/parity/frontend/README.md`. The differ output quoted below is
`rust/parity/frontend/diff-stub-output.txt`.

### What was built

| route | mount | component | reference ops | port ops now issued |
| --- | --- | --- | --- | --- |
| `/workflows` | `app.rs:307` | `WorkflowIndexPage` (`pages/core_index.rs:884`) | `GetCoreWorkflows` → root `coreWorkflows` on `/graphql` | same operation, same variables (`first:60`, `orderBy:UPDATED_AT DESC`, `filter` `IS_SYSTEM IS false`), same plane |
| `/workflow/:id` | `app.rs:308` | `WorkflowShowPage` (`core_index.rs:1225`) + `WorkflowShowEditor` (`core_index.rs:1414`) | `GetCoreWorkflow` → `coreWorkflowById`, `GetCoreWorkflowVersions` → `coreWorkflowVersionsByCoreWorkflowId`, `GetCoreWorkflowRunInsights` → `coreWorkflowRunInsights`, all `/graphql` | same three, same order (`core_index.rs:1275`, `:1283`, `:1291`), issued one after another inside a single `spawn_scoped` |
| `/agents` | `app.rs:309` | `AgentIndexPage` (`core_index.rs:1036`) | `FindManyAgents` → root `findManyAgents` on `/metadata` | same operation, same plane |
| `/agent/:id` | `app.rs:310` | `AgentShowPage` (`core_index.rs:1507`) | `FindOneAgent` → root `findOneAgent` on `/metadata` | same operation; a null record, a missing `id` and an empty projection all route to `/not-found`, as the reference does |

The list pages reuse the shell already on `main` — `CoreIndexShell` / `CoreIndexHeader` / `CoreIndexPrimaryButton`
(`core_index.rs:784`, `:767`, `:843`) and `GridEmptyState` from `src/record_empty_state.rs` — plus `PageTitle`;
the show page reuses `CoreShowSkeleton` (`core_index.rs:1386`) while in flight. No server file was touched, and
no fixture was invented — every string and number in the markup either comes from the response or is already
on `main`.

The route-specific wire requests match on all three pairs, from `*-requests.json`:

| route | reference | port |
| --- | --- | --- |
| `/workflows` | `GetCoreWorkflows` (POST `/graphql`) | `GetCoreWorkflows` (POST `/graphql`) |
| `/workflow/:id` | `GetCoreWorkflow`, `GetCoreWorkflowVersions`, `GetCoreWorkflowRunInsights` | the same three, same order |
| `/agents` | `FindManyAgents` (POST `/metadata`) | `FindManyAgents` (POST `/metadata`) |
| `/agent/:id` | `FindOneAgent` (POST `/metadata`) | `FindOneAgent` (POST `/metadata`) |

Around the route, the two shells still differ: the reference boot fires `GetCurrentUser`, `FindMinimalMetadata`,
`GetPublicWorkspaceDataByDomain`, `FindManyApplications`, `MyConnectedAccounts`, two `AddQueryToEventStream`
and `TrackAnalytics` (plus `ObjectMetadataItems`, `FindAllRecordPageLayouts`, `FindAllRecordFormPageLayouts`,
`FindManyLogicFunctions`, `FindManyNavigationMenuItems`, `FindManyCommandMenuItems`, `FindManyFrontComponents`
on `/workflows`); the port fires `PublicWorkspaceData` and `GET /metadata` instead and no analytics or
SSE registration. Those are shell-wide differences, not this cluster's, and are listed as such.

### Measured

Card region, `/workflows` light: reference content area `1219x852@(221,48)`, port `.core-index-card`
`1219x852@(221,48)` → **0px on all four axes**. (Before the fix the port card was 217.1 high: `.workspace-main`
is `display:block`, so `flex:1` on the root did nothing. Pinned by
`the_card_region_fills_the_shell_so_the_reference_centres_the_empty_state` in `core_index.rs` tests.)

The two list pages are not on the same branch today, because of what the two databases hold (see
"Structural limits"). So the state internals are paired twice, error-vs-error and empty-vs-empty:

*error-vs-error* — reference `/agents` card (its `findManyAgents` returns `FORBIDDEN` for the probe
user) against the port `/workflows` card (its `coreWorkflows` root is absent, so the error branch
renders). The two cards render the same component, so every style agrees:

| node | reference | port | delta |
| --- | --- | --- | --- |
| placeholder box | 160x100.2 | 160x100.2 | 0 |
| content block | 1219x44.9 | 1218x44.9 | width −1 |
| headline | 178.5x19, fs 15.99, fw 600 | 178.5x19, fs 15.99, fw 600 | x +0.5, y +24 |
| description | 609.5x17.9, fs 11.96 | 609x17.9, fs 11.96 | width −0.5, x +0.7, y +24 |
| state container | 1219x852@(221,48) | 1218x804@(222,96) | w −1, **h −48, y +48** |

The `+48` is not the empty state's own error. The reference has no bar above the content at
`/workflows` (its only top band is the settings drawer, `x -280`, hidden) and puts the page title inside
the card; the port renders a global 48px `app-header` (`src/layout.rs:996`) above the content, so the
card starts at y 96 where the reference's starts at y 48. Closing that row means moving the title into
the card and hiding the band on these two routes — recorded below, not attempted blind.

*empty-vs-empty* — the port `/agents` card (the branch it can reach: the root exists, the workspace has
no agents) against the reference `/workflows` card (its `coreWorkflows totalCount` is 0):

| node | reference `/workflows` | port `/agents` | delta |
| --- | --- | --- | --- |
| placeholder box | 160x100.2 | 160x100.2 | 0 |
| content block | 1219x44.9 | 1218x44.9 | width −1 |
| headline | 181.1x19 | 191.4x19 | **x +11.7, y −4.1**, width +10.3 (different copy) |
| description | 609.5x17.9 | 609x17.9 | width −0.5, x +0.7, y −4.1 |

The CTA row cannot be paired: the port's `/workflows` reaches no CTA because the list root is missing,
and the port's `/agents` empty branch has no CTA — the reference list has one only on `/workflows`.
Recorded below rather than invented.

Node counts, same origin, same theme: reference 157 / port 182 on `/workflows`, reference 153 / port
197 on `/agents`. The surplus is shell chrome plus the `Filter`/`Sort` buttons the reference renders only
over rows (reference has none of them in either of its branches).

`/agent/:id` is verified behaviourally rather than geometrically: the port at `/agent/00000000-0000-4000-8000-000000000000`
redirects and its capture reports `url: http://127.0.0.1:3077/not-found`, `title: "Page Not Found | Nudge"`
(155 nodes) — the same two facts the reference records for the same request. Its `FindOneAgent` document is
pinned against the reference's own capture by `the_wire_documents_match_the_operations_captured_from_the_reference`
(`core_index.rs` tests), which asserts operation name, GraphQL plane and root field for all five operations.

`/workflow/:id` unreachable id: reference message `172.7x900@(220,0)` vs port `.core-route-unavailable`
`226.1x852@(221,48)` — width +53.4 (the port's sentence is longer), height −48 and y +48 (the same 48px
band), x +1 (the card's `border-left`), `gap` normal → 8px. The port now renders a single untranslated
sentence with no affordance, which is what the reference renders; the copy itself is a recorded open row.

Gates for this cluster on the branch tip: `cargo fmt --all --check` 0 diffs,
`cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` 0,
`cargo check -j 2 --target wasm32-unknown-unknown -p nudge-front-app` 0 errors,
`cargo test -j 2 -p nudge-front-app --bins core_index` 14 passed / 0 failed (the crate has no lib target).
Four of them are wire-contract pins against the reference's own captures, the rest are CSS/DOM pins on the
ported shell; the reference documents they are pinned to are in `reference-graphql-documents.json`, which
`extract-reference-documents.py` regenerates from the `*-requests.json` artifacts.

### Open tasks (clusters 1–2)

1. **`coreWorkflows` now resolves on the core plane; `/metadata` still rejects it, which is what the
   reference does there too.** The resolver is `rust/crates/server/src/workflow/core_list.rs`
   (`core_workflows` at `:764`), declared in `CORE_ROOT_FIELDS` at `query/entry/graphql.rs:3576` and
   dispatched at `:3614`. The contract it is pinned to is the reference frontend's own document
   (`rust/parity/workflow-roots/get-core-workflows.graphql`, captured from `:3001`), which asks for node
   `id,name,statuses,workspaceWorkflowId,isSystem,visibility,canChangeVisibility,updatedAt`,
   `pageInfo{endCursor,hasNextPage}`, `totalCount` and
   `runSummaries{coreWorkflowId,runCountLast14Days,isRunCountLowerBound,recentRuns{id,status,createdAt}}`.
   The shape this row previously paraphrased — `hasPreviousPage`, `startCursor`,
   `lastPublishedCoreWorkflowVersionId`, `applicationId`, `createdAt`, `trigger`, `workflowId`,
   `successCount`, `failureCount`, `runtimeSeconds` — is in neither that document nor the reference's wire
   response (`rust/parity/workflow-roots/2026-12-03-reference-graphql-empty.json`), so none of it is ported.
   Introspection cannot pin any of it: the family is hidden on both planes (0 occurrences of `coreWorkflows`
   in `rust/parity/workflow/reference-workflow-schema-2026-12-03.json`, 664 types on `/graphql` against 730
   on `/metadata`), so the differ has no rows for it and the ledger evidence is live captures plus tests —
   recipe and ceiling in `rust/parity/workflow-roots/README.md`. Still open here:
   (a) `CoreWorkflowVersion` and the version roots have no port counterpart, so a workflow's version list and
   the editor's version switching remain unbacked; (b) the reference answers request-level coercion with
   HTTP 400 and reports 3-4 validation errors at once, the core plane answers 200 with the first one
   (`query/entry/graphql.rs`, owned by the error-transport lane); (c) literals and variables are worded
   differently by the reference (`Field "CoreWorkflowFilterInput.logicalOperator" of required type …` for a
   literal, unqualified for a variable) and the port's parsed `FieldSelection` has already lost that
   provenance, so the port pins the unqualified form; (d) the `/workflows` card's populated branch has not
   been re-captured in a browser this lane — the page already issues `GetCoreWorkflows`
   (`pages/core_index.rs:884`), but `rust/crates/front-app/**` is outside this lane's ownership.
2. **No `/metadata` field `agents` on the port.** `FindManyAgents` reaches a workspace whose agents root is
   absent here, which is why the port `/agents` list renders the "Something went wrong" branch on the
   reference and the empty branch on the port. The reference's populated list cannot be paired either way
   because its own workspace holds zero agents and it is read-only.
3. **48px band above these two cards** — `rust/crates/front-app/src/layout.rs:996` always renders the
   global `header.app-header` and `layout.rs:1105` puts the outlet in `main.workspace-main`, which
   `assets/style.css:323` gives only `min-width:0; overflow:auto` (block, not flex). The reference has no
   top band on `/workflows` (its only band is the drawer, off-screen at `x -280`) and puts the page title
   inside the card. Needs the shell decision (hide the band on these routes, move `PageTitle` into
   `.core-index-header`); measured, not attempted.
4. **Copy** — `.core-route-unavailable` renders the port's own sentence for an unreachable workflow and the
   empty branch's heading is the port's own ("Something went wrong" matches the reference only in the
   error branch, not in the CTA copy on `/workflows`). No translation key exists yet for the CTA strings.
5. **`Filter` button shown over a card with no rows** — `CoreIndexFilterButton` (`core_index.rs:823`) is
   emitted unconditionally in both header action rows (`core_index.rs:975`, `core_index.rs:1133`), so it sits
   on the empty/error card at `24x24@(1372,59.5)`. The reference DOM has no such node in either branch (its
   list controls appear over rows), so the port's control-row geometry cannot be paired at all.
6. **No `ToastContext` provider mounted in the workspace shell** — the reference shows a `Forbidden resource`
   toast for these failures; the port stays silent. Would need a provider in `src/layout.rs`, outside this
   lane.
7. **`.core-index-*` rules live in the crate, not in an asset file** — they are injected at runtime by
   `ensure_core_index_css` (`core_index.rs:660-679`, `style.set_text_content(CORE_INDEX_CSS)`) while the rest
   of the shell ships as `<link data-trunk rel="css">` entries in `index.html:82-100`; that part works
   (`empty-states-b25b6bf552e21db2.css` returns `200 text/css`, 2727 bytes, from the :3077 bundle). Because
   the injector is wasm-only with a non-wasm no-op twin at `core_index.rs:680-681`, the constant is read only
   by tests on the host target, hence `#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]` at
   `core_index.rs:199`. Moving these rules to `assets/core-index.css` + one link line would delete the
   injector and let the CSS assertions read the file the way `record_index.rs:5249` reads `record-table.css`;
   `index.html` is owned by the parent, so it is recorded rather than done.
8. **Not ported, deliberately** — `CoreObjectShowPageTabList`, the read-only step summary inside
   `CoreWorkflowEditor` and the mobile breadcrumb. The show page renders the workflow's name and
   version/run summary, not an editable step canvas.
9. **Untouched stub mounts, all still `StubPage`** — `/chat/*rest` (`app.rs:314`) from cluster 2 and the
   utility set `/sync/emails`, `/invite-team`, `/book-call`, `/plan-required`, `/authorize`
   (`app.rs:296-300`), `/inbox/*rest`, `/home`, `/page/:id`, `/dpa` (`app.rs:315-318`). Cluster 3 (below)
   replaced three of the onboarding mounts and lists what still blocks the other three. No partial wiring:
   each route named here still renders the stub, so none of them carries an unverified parity claim.

### Cluster 3: the onboarding chain

Code, harness and artifacts: commit `02f12f92` (this section is the docs-only follow-up).

Three mounts replaced with real pages, in `rust/crates/front-app/src/pages/onboarding.rs` (new module,
declared at `pages.rs:48-49`, mounted at `app.rs:291-293`):

| route | component | mount |
| --- | --- | --- |
| `/verify-email` | `VerifyEmailPage` (`pages/onboarding.rs:525`) | `app.rs:291` |
| `/reset-password/:token` | `PasswordResetPage` (`pages/onboarding.rs:610`) | `app.rs:292` |
| `/invite/:hash` | `InvitePage` (`pages/onboarding.rs:808`) | `app.rs:293` |

Shared parts: the copy table (`:28-50`), `ONBOARDING_CSS` (`:85-265`) injected once per mount by
`ensure_onboarding_css` (`:267`, with the non-wasm no-op twin at `:289`) into a
`style[data-onboarding-styles]` host (`:82`) — the same runtime-injection idiom as `core_index.rs:660`,
for the same reason (`index.html` belongs to the parent); the transport helpers `post_auth_json` (`:302`)
and `execute_metadata` (`:309`); the two `/metadata` mutations the reference issues after a token,
`SignIn` (`:54`) and `GetAuthTokensFromLoginToken` (`:65`); `EmailVerificationFailed` (`:445`),
`OnboardingLoader` (`:422`), `OnboardingPending` (`:433`), `toast_view` (`:400`), and
`password_length_is_valid` (`:605`). Every branch is the reference's own: pending (pulse logo + label),
invalid-link toast → `/welcome`, failed card, reset skeleton → form → rejected, invite workspace-found →
`AuthPage`, missing-workspace toast → `/welcome`.

No invented fixture: each page drives a real row on the port's own database. The reset form's accepted
branch was reached by inserting a live `PASSWORD_RESET_TOKEN` into `core."appToken"` of
`nudge_stub_parity` (value stored as sha256 hex, the server's own `hash_token` rule at
`crates/server/src/auth/account_tokens.rs:101`), so `nudge-reset-form-*` is the server's validation
answer, not client-side state. The recipe is in `rust/parity/frontend/README.md`.

Reference ops vs the ops the port now issues (from the `*-requests.json` frames):

| route | reference | port |
| --- | --- | --- |
| `/verify-email?…token=…` | `POST /metadata` × 3: `GetPublicWorkspaceDataByDomain`, `VerifyEmailAndGetLoginToken`, `TrackAnalytics` | `POST /auth/verify-email` (`:75`, body `{email, emailVerificationToken}`) + `POST /metadata` `PublicWorkspaceData`; on success `POST /metadata` `GetAuthTokensFromLoginToken` (`:335`) |
| `/reset-password/<uuid>` | `POST /metadata` × 3: `GetPublicWorkspaceDataByDomain`, `ValidatePasswordResetToken`, `TrackAnalytics` | `POST /auth/validate-password-reset-token` (`:77`, body `{passwordResetToken}`) + `POST /metadata` `PublicWorkspaceData`; submit → `POST /auth/update-password-via-reset-token` (`:78`), then `SignIn` + `GetAuthTokensFromLoginToken` (`:355`) |
| `/invite/<hash>` | `POST /metadata` × 3: `GetPublicWorkspaceDataByDomain`, `GetWorkspaceFromInviteHash`, `TrackAnalytics` | `POST /auth/workspace-from-invite-hash` (`:79`, body `{inviteHash}`) + `POST /metadata` `PublicWorkspaceData`, then `GetPublicWorkspaceDataByDomain` |
| resend (failed card) | `POST /metadata` `SendEmailVerification` | `POST /auth/resend-email-verification-token` (`:76`, body `{email}`) |

Measured, both themes (`rust/parity/frontend/onboarding/diff-onboarding-dark.txt` and
`diff-onboarding-light.txt`; 5 pairs each, 22 probed rows identical per theme):

- **Error card** `nudge/reference-verify-email-token{,-light}`: **46 nodes on both sides**, and every
  probed row reports `identical box and probed styles` — headline, subtitle, email chip, the circular
  icon and its `mail-x` glyph (frame 40×40 @(700,332), `border-radius: 100%`, `border: 2px solid`,
  `box-shadow: -4px 4px 0 -2px`, content-box), both buttons, the button content span and the label span —
  except two rows that differ in *content*, not geometry: `toast message` (reference
  `There is an issue with your token. Please try again.` vs port `Invalid email verification token`) and
  `toast icon` (`tabler-icon-alert-triangle` vs `tabler-icon-circle-x`). Open rows 1 and 2.
- **Superseded by a state-controlled re-capture (2026-12-03, `feature/auth-capture` `6a61cf50`, merged as
  `1f2243e0`)**: the batch N numbers above came from a capture where 22 of 24 rows compared different pages
  (invalid reference tokens bounced to `/objects/probes` and `/welcome`) and no computed-style leg ran.
  `rust/parity/auth-flow/AUTH-CAPTURE-2.md` is the valid set: 24 rows, 0 match, 0 style-match,
  20 routing-match, 2 delta, 2 unproven, against port build `12ebefb4942b02ec`. The 20 `routing-match` rows
  prove the redirects empirically (`/reset-password-token`, `/workspace-activation`, `/create/profile`,
  `/sync/emails` and the rest land on `/welcome` on BOTH sides) instead of assuming them. The 2 `delta` rows
  are the `/verify-email` error card in both themes (18+3 element pairs, 0 text-delta-free pairs, 2 icon
  glyph deltas, 19 structural residuals) — note the bundle they were captured against predates the toast-icon
  and copy fixes now on main, so they are re-measure inputs, not the current behaviour. The 2 `unproven` rows
  are `/invite-hash`: the reference renders its invite card while the port redirects to `/welcome`, and the
  port's own hash selection (see below) has not been re-run yet.
- Six of those rows were live deltas before the measurement loop and are identical now, each fixed from
  the capture: button `border-radius` `--t-border-radius-lg` → `--t-border-radius-md` (32px → the
  reference's 16px, `:179`), the missing label span (42 → 46 nodes, `:218`), the missing
  `transition: background 0.1s ease` (0s → 0.1s, `:179` plus the reduced-motion override at `:194`),
  the global squircle ring → `corner-shape: round` on the icon (`:134`, matching upstream
  `OnboardingModalCircularIcon.tsx:10`), the literal space between the subtitle and the email chip
  (−3.7px width / ±1.8px x, `:489-492`), and a doubled `div.onboarding-layout` in the pending branch
  (10 → 9 nodes, `OnboardingPending` `:433`).
- **`/welcome` landing** after the invalid-token redirect: 56 nodes (reference) vs 31 (port). That page is
  the pre-existing `AuthPage`, not a page in this cluster; the rows it reports are the shared
  `t-button-label` (`display: block` → `inline`, `height: 16px` → `auto`), a reference-only toast node,
  and the workspace-name-driven text deltas (`Welcome, My Workspace.` against `Welcome, FK Scalar Proof.`:
  width +3px, x −1.5px, from the different fixture names). Recorded in open rows 5, 6 and 9.
- **`/invite/<valid hash>`**: 37 (reference) vs 31 (port). The reference renders its own invite heading
  (`f5jqen4` 245.2×24 @(597.4, 404.5)) where the port renders `AuthPage`'s welcome heading
  (`auth-heading-text` 256×24 @(592, 404.5)) — open row 5.
- **Port-only**: the accepted reset form (`nudge-reset-form{,-light}`) measures heading 175.1×24 @(632.5,
  390), both inputs 440×32 @(500, 446) and @(500, 490), submit 139.7×32 @(650.2, 542), field error slot
  113.7×16. The reference's accepted branch cannot be captured because minting a reset token there writes
  to the read-only database (open row 8).
- **Before/after**: the preserved `nudge-{verify-email,reset-uuid,invite-hash}-before-*` frames hold the
  8-node `StubPage` for the same URLs, which is the only honest "what changed" pair for a stub.

Gates on the branch tip after these edits: `cargo fmt --all --check` clean,
`cargo test -j 2 -p nudge-front-app --bins onboarding` 8 passed / 0 failed,
`cargo clippy -j 2 -p nudge-front-app -p nudge-front-ui --all-targets -- -D warnings` 0,
`cargo check -j 2 --target wasm32-unknown-unknown -p nudge-front-app` 0 errors,
`CARGO_TARGET_DIR=/private/tmp/nudge-fe-stub-target trunk build --release` 0 errors; the `:3077` bundle
was rebuilt and re-captured after the last change, so the frames above come from the shipped wasm.

### Open tasks (cluster 3)

1. **The port derives the auth copy client-side; the server never emits `userFriendlyMessage`.** The
   original wording of this row claimed `decode_json_response` drops the `error` token — that mechanism is
   stale on main: `ClientError::Response` carries `code: Option<String>`
   (`rust/crates/front-core/src/client.rs:164-169`) and `response_code`
   (`rust/crates/front-core/src/client.rs:522-538`) reads `extensions.code`, then falls back to the REST
   body's `error` key, so `/auth/verify-email`'s `INVALID_TOKEN` reaches the caller as a code. What is still
   missing is the reference's server-side copy: `AuthError::Body`
   (`rust/crates/server/src/auth/error.rs:103-111`) serialises `statusCode`, `messages` and `error`, and no
   `userFriendlyMessage` anywhere in the file, so
   reference's `userFriendlyMessage` (`{id, message}`, derived in the server exception layer, upstream
   `twenty-server/.../email-verification.exception.ts:27`) has no port counterpart — the port now derives
   the equivalent text client-side from the 8-code table at
   `rust/crates/front-app/src/pages/onboarding.rs:309` via `email_verification_friendly_message`
   (`:335`, used by both the verify and the resend legs). Same rendered sentence, different owner of the
   derivation: a contract difference that stays open, not a closed row.
2. **Error-tone icon name — fix landed, closing capture outstanding.**
   `rust/crates/front-ui/src/components/toast.rs:35-36` now maps both the warning and the error tone to
   `alert-triangle`, pinned by `error_tone_renders_the_upstream_alert_triangle_glyph` (`:374`, which asserts
   the `tabler-icon-alert-triangle` glyph is present AND `tabler-icon-circle-x` is absent). This row closes
   only when a re-capture against a wasm built from this tree shows `alert-triangle` on the port side in both
   themes; the `2 delta` rows in `rust/parity/auth-flow/AUTH-CAPTURE-2.md` were measured against port build
   `12ebefb4942b02ec`, which predates the change, so they are not that evidence. Re-measure command:
   `cd rust/crates/front-app && CARGO_TARGET_DIR=/tmp/nudge-target-auth-flow trunk build --release`, then
   `DIST_SRC=$PWD/dist PORT=3026 sh rust/parity/auth-flow/run-port-legs.sh`.
3. **Plane and operation-name divergence is real, not cosmetic** — the reference runs all three flows as
   `/metadata` GraphQL mutations (`VerifyEmailAndGetLoginToken`, `ValidatePasswordResetToken`,
   `GetWorkspaceFromInviteHash` — pinned by `the_rest_bodies_use_the_argument_names_captured_from_the_reference`,
   `pages/onboarding.rs:888`) while the port answers them as `/auth/*` REST routes that already exist on
   `main`. The pages follow the port's server; the wire shapes therefore differ per route even though the
   DOM matches.
4. **No `TrackAnalytics` on the port** — the reference's third request on all three routes has no
   counterpart, so the port's request count stays one short. Server-side work, outside this lane.
5. **Invite-mode heading and `inviteHash` forwarding live in `auth.rs`** — the reference's `/invite/<hash>`
   keeps the invite heading and forwards the hash to sign-up; the port renders `AuthPage`'s welcome heading
   because the invite mode is not carried into it (`rust/crates/front-app/src/auth.rs:67`, `:202`, `:278`).
   `auth.rs` is not owned by this lane, so `InvitePage` delegates to `AuthPage` as-is.
6. **`t-button-label` differs from upstream's button label span on the shared auth button** —
   `display: block` and `height: 16px` upstream vs `inline` / `auto` on the port
   (`rust/crates/front-ui/src/components/button.rs:110`), which is why the same span matched inside
   `EmailVerificationFailed` (this lane's own `.onboarding-button-label`, `pages/onboarding.rs:218`) but
   not on `AuthPage`'s Continue button. Shared component, recorded rather than changed.
7. **The reset inputs' spring reveal is not ported** — upstream wraps each field in a
   `motion.div` with `stiffness: 800, damping: 35`
   (`twenty-front/src/pages/auth/PasswordReset.tsx:224`, `:245`); the port fades the block with the
   bundled `animated-ease-in` keyframes (`pages/onboarding.rs:118`), which is what the failed card uses
   and measures identically there. A per-field spring needs a motion runtime that does not exist here.
8. **Reference frames for the accepted states are unreachable** — a valid reset token, a verified email
   and a populated invite all require writing to `twenty_ref`. Those branches are pinned by tests and by
   port-only captures, and are marked as such in `diff-onboarding-*.txt` headers rather than claimed as
   two-sided.
9. **Document title** — `Twenty` vs `Nudge` on every frame; `index.html` is owned by the parent.
10. **Font-advance residuals on `AuthPage` text** (±3px heading, −4.2px avatar tile) come from the
    vendored font metrics recorded by the settings planes, not from this cluster's CSS; no rule in
    `ONBOARDING_CSS` affects them.
11. **`/workspace-activation`, `/create/profile`, `/getting-started` keep their `StubPage` mounts** at
    `app.rs:294`, `app.rs:295` and `app.rs:309`. The port has no `activateWorkspace`,
    `gettingStartedProgress`, `updateGettingStarted`, `prepareGettingStartedWorkflow` or
    `getGettingStartedWorkflowPreviews` root on either plane, and the reference's populated states are
    write-only to reach; the landing-state frames that do exist
    (`onboarding/reference-{workspace-activation,create-profile,getting-started}*-*.json`) show the
    redirect, so a page built on them would be a guess. Left as stubs by design.

### Cluster 4: the utility routes

`rust/crates/front-app/src/pages/utility.rs` (new), mounted at `app.rs:302-306`, `app.rs:321-323`.
Artifacts: `rust/parity/frontend/utility/` (`reference-*` = the read-only reference,
`nudge-*` = this branch's build, `nudge-before-*` = the same routes on the `StubPage` mounts, inputs
pinned in `utility/routes-desktop.json` and `utility/routes-mobile.json`, landings in
`utility/{reference,nudge}-routes.json`).

A fresh 12-route sweep of the reference - reproduced byte-for-byte the frames captured before this
cluster was written - shows that for an onboarded workspace none of these nine routes is a content
page: each is a gate that leaves the route. The port now runs the same gates off its own data instead
of printing a placeholder.

| route | component | reference lands | port lands | url match |
| --- | --- | --- | --- | --- |
| `/home` | `HomePage` `utility.rs:100` | `/objects/probes?viewId=…` (379) | `/objects/people` (830) | shape |
| `/home` at 390×844 | `HomePage` | `/home` (76) | `/home` (157) | yes |
| `/sync/emails` | `OnboardingStepGate` `utility.rs:124` | `/objects/probes` (379) | `/objects/people` (830) | shape |
| `/invite-team` | `OnboardingStepGate` | `/objects/probes` (379) | `/objects/people` (830) | shape |
| `/book-call` | `OnboardingStepGate` | `/objects/probes` (379) | `/objects/people` (830) | shape |
| `/plan-required` | `OnboardingStepGate` | `/objects/probes` (379) | `/objects/people` (830) | shape |
| `/authorize` | `AuthorizeGate` `utility.rs:159` | `/not-found` (982) | `/not-found` (155) | yes |
| `/authorize?clientId=…` | `AuthorizeGate` | `/not-found` (982) | `/not-found` (155) | yes |
| `/inbox` | `InboxRedirect` `utility.rs:112` | `/chat` (239) | `/chat` (154) | yes |
| `/inbox/thread-0001` | `InboxRedirect` | `/chat/thread-0001` (239) | `/chat/thread-0001` (154) | yes |
| `/page/<uuid>` (no such layout) | `PageLayoutGate` `utility.rs:170` | `/not-found` (982) | `/not-found` (155) | yes |
| `/page/<uuid>` (a real `DASHBOARD` layout) | `PageLayoutGate` | `/not-found` (982) | `/not-found` (155) | yes |
| `/dpa` | `StubPage` `app.rs:324` (unchanged) | `/settings/legal/dpa` (477) | `/dpa` (154) | open row 6 |

Measured:

- **The gates leave no frame behind.** The port's own baselines - a direct hit on `/objects/people`
  (830 nodes, `nudge-people-baseline-*`) and on `/not-found` (155 nodes, `nudge-notfound-baseline-*`) -
  are exactly the node counts every redirected route reports, so the transient `div.route-gate`
  contributes 0 nodes to the landed page. Node-count differences against the reference on those rows
  are the landed pages' own parity (people table 830 vs the reference's probes table 379; not-found
  155 vs 982; chat 154 vs 239) and belong to those rows, not to this cluster.
- **`/home` + the four steps**: 6 → 8 nodes-stub before, 830 after on the steps
  (`nudge-before-{sync-emails,invite-team,book-call,plan-required}-dom.json` held 8 nodes; the stub
  `/home` held 154). The step gate issues `CurrentUserOnboardingStatus` (`utility.rs:20`) on
  `/metadata` and the port answers `{"data":{"currentUser":{"onboardingStatus":"COMPLETED"}}}` for the
  fixture user, which is what releases it; the reference reads the same field through `GetCurrentUser`.
  `step_gate_target` (`utility.rs:44`) keeps the user on the route when the status still equals the
  step's own token (`SYNC_EMAIL`, `INVITE_TEAM`, `BOOK_CALL`, `PLAN_REQUIRED`).
- **`/inbox/*rest`**: 154 → the same 154-node frame at `/chat` and `/chat/thread-0001` - the splat is
  carried verbatim by `inbox_target` (`utility.rs:51`), so the tail survives; the chat page itself is
  still a stub (`app.rs:320`, open row 7).
- **`/page/:id`**: the port issues `GetPageLayout` and answers
  `{"data":null,"errors":[{"message":"Page layout not found","extensions":{"subCode":"PAGE_LAYOUT_NOT_FOUND","code":"NOT_FOUND"}}]}`;
  `standalone_page_layout_present` (`utility.rs:59`) treats the error branch and a `null` field alike
  and additionally requires `type == "STANDALONE_PAGE"`, which is upstream's predicate
  (`usePageChangeEffectNavigateLocation.ts:224-231`). Both captured cases therefore leave the route: the
  unknown uuid (`page-id`) and a layout id that really exists on each side but is a `DASHBOARD`
  (`page-dashboard`, reference `670e5340-fa36-4334-a941-a2cc1b974bdc`, port
  `30139f19-2d1f-5b30-bf5e-01daaa0b99b2`, read with a read-only `select id, type from core."pageLayout"`),
  where the reference resolves through `FindOnePageLayoutType` instead.
- **`/authorize`**: the port has no client lookup (open row 4), so both captured cases resolve to
  `/not-found`, which is what the reference renders for them.
- **The four not-found landings were read as pictures, not only as node counts**
  (`{reference,nudge}-{authorize,authorize-client,page-id,page-dashboard}.png`): both sides show the same
  "Off the beaten path" page with the same three strings, but the reference renders it as an
  `ErrorState` over a blurred backdrop with a 404 illustration and a filled button, while the port
  renders the shared placeholder block. The measured numbers are open row 10; the route behaviour
  (which URL the gate leaves you on) is identical.
- Tests: 7 in `pages/utility.rs` (pure helpers plus two that read
  `utility/reference-routes.json` through `include_str!` and pin the reference's landing paths:
  `/objects/*` for the home and step routes, `/chat` + `/chat/thread-0001` for inbox, `/not-found` for
  authorize with and without a client id and for both captured page layouts (an unknown id and a real
  `DASHBOARD` one), `/settings/legal/dpa` for dpa, `/home` for the mobile viewport).
- Legs: `cargo fmt --all --check` 0, `cargo clippy -j 2 -p nudge-front-app -p nudge-front-ui
  --all-targets -- -D warnings` 0, `cargo check -j 2 --target wasm32-unknown-unknown -p nudge-front-app`
  0 errors, `cargo test -j 2 -p nudge-front-app --bins` 410/410, `trunk build --release` 0.

### Open tasks (cluster 4)

1. **The redirect target is the port's static index, not a resolved default home page.**
   `HomePage` (`utility.rs:100`) and `OnboardingStepGate` (`utility.rs:44`) navigate to `/`, which
   `IndexRedirect` (`app.rs:353-355`, mounted at `app.rs:309`) sends to `/objects/people`; the reference
   resolves `/` to `landingPath` (`usePageChangeEffectNavigateLocation.ts:207-208`), which came out as
   `/objects/probes?viewId=a95ab180-aeec-437f-b059-83eb2e95cec7` for the captured user, and can itself
   return NotFound (`useDefaultHomePagePath.ts:121`) - a resolution the port does not have.
   The port has no last-visited/default-object store, so the shape matches and the object does not.
2. **The mobile home content is not ported and the mobile nav has no active state.** `home-mobile`
   measures 76 nodes in the reference against 157 on the port at 390×844, and the two frames differ in
   what they show: the reference renders `MultiWorkspaceDropdownButton` (workspace name + chevron) over a
   `Workspace` section header and its object nav list (`MobileHomePage.tsx:45-61`), the port renders an
   empty viewport under the same bottom pill. The pill itself is already ported and matches closely -
   `layout.rs:1107-1120` with `record-table.css:13-60` - measured at 43.1×43.1, `border-radius: 50%`,
   icon 21.5×21.5, colour `display-p3 0.482 0.482 0.482` on both sides, with the second button 1.0px
   further right (x 66.6 vs 65.6). What is missing is the active tab's persistent circle: the reference's
   home button carries `background: color(display-p3 1 1 1 / 0.102)` and the port's only background rule is
   `:hover` (`record-table.css:50-51`), and its home button points at `/getting-started` (still a stub)
   rather than at the mobile home. `Navigate` to the default home page on desktop
   (`MobileHomePage.tsx:41-43`) is the branch this lane ported; the breakpoint comes from
   `MobileMediaQuery.ts:4` + `MobileViewport.ts:3` and is pinned in `MOBILE_MEDIA_QUERY`
   (`utility.rs:15`). Owned by `layout.rs`/`WorkspaceLayout` and `record-table.css`, outside this lane.
3. **The four step screens themselves are unported** - upstream `SyncEmails`, `InviteTeam`, `BookCall`,
   `ChooseYourPlan` under `OnboardingStepLayout` (`useCreateWorkspaceAppRouter.tsx:199-241`). Their
   populated states need a user still inside the step; the port never produces `BOOK_CALL` or
   `PLAN_REQUIRED` (`crates/server/src/metadata/api/selection.rs:8328`, `:8468-8471` declare the enum values; the producer ladder in `crates/server/src/auth/onboarding.rs:93-108` only ever yields `WORKSPACE_ACTIVATION`, `SYNC_EMAIL`, `PROFILE_CREATION`, `INVITE_TEAM`, `COMPLETED`), and
   moving the reference user back a step would write to `twenty_ref`. The gates are therefore
   two-sided only for the released branch; the in-step branch is pinned by tests.
4. **The authorize consent screen is blocked server-side.** `crates/server/src` has no `getApiClient`
   root at all (grepped), and `authorizeApp` is only a `STUB_ROOTS` entry
   (`crates/server/src/metadata/api/service.rs:10499-10503`, list head `:9878`, arguments declared at
   `crates/server/src/metadata/api/selection.rs:6060`) whose resolver answers
   `{"__typename":"AuthorizeApp"}` through `stub_root_value`
   (`crates/server/src/metadata/api/service.rs:11630-11645`, reached from
   `crates/server/src/metadata/api/handlers.rs:254`). So no app can be identified and no consent can be
   granted. Upstream reads
   `client_id` falling back to `clientId` (`Authorize.tsx:175`) and navigates to NotFound when the
   client cannot be resolved (`:198-207`) - the port cannot resolve any client, so `AuthorizeGate`
   takes that branch for every request. Needs a server-side client registry read first.
5. **A populated `/page/:id` cannot be paired from either side.** `twenty_ref` holds 22 `RECORD_PAGE`,
   38 `RECORD_FORM` and 1 `DASHBOARD` layout and no `STANDALONE_PAGE` row; the port's own database holds
   294 / 518 / 14 of the same three kinds and no `STANDALONE_PAGE` either (both counted with a read-only
   `select type, count(*) from core."pageLayout" group by type`). Upstream sends any layout whose
   `getPageLayout.type` is not `STANDALONE_PAGE` to NotFound
   (`usePageChangeEffectNavigateLocation.ts:224-231`), which is the branch the paired dashboard-id
   captures measure - both sides report `/not-found` - and the port has no standalone-page renderer to
   reach: the read path `crates/server/src/metadata/api/page_layouts.rs:465-470` answers
   `Page layout not found` from `:200-201`.
6. **`/dpa` keeps its `StubPage` mount** at `app.rs:324`. The reference's own guard turns the route into
   a settings path (`usePageChangeEffectNavigateLocation.ts:211-212` maps `/dpa` to
   `SettingsPath.LegalDpa`), and the captured landing `/settings/legal/dpa` (477 nodes) follows
   `GetDpaAgreements` and `GetDpaPreview`; neither root exists
   on the port, and the settings plane has no `legal` section to route to
   (`front-core/src/access_context.rs:172-183`, fallback key list `front-app/src/settings.rs:106-116`).
7. **`/chat/*rest` is still a stub** at `app.rs:320`, so the inbox redirect lands on it (154 nodes vs
   the reference's 239). The routing half of this pair is done; the chat surface is not.
8. **`TrackAnalytics` is missing on the port** (same row as cluster 3 open row 4) - the reference fires
   it on all twelve of these routes, the port never does.
9. **The viewport check runs once.** `HomePage`'s effect (`utility.rs:102-105`) has no reactive
   dependency, so a mobile visitor who resizes past 768px is not redirected; upstream `useIsMobile`
   subscribes to the media query list.
10. **The `/not-found` page the gates land on is not the reference's page.** Four of this cluster's
    routes end there (`authorize`, `authorize?clientId=`, `page-id`, `page-dashboard`) and the frames
    differ: headline 20.02px / weight 600 / line-height 30.03px at y 519.1 (reference) against 26px /
    700 at y 417.5 (port); description 11.05px in the secondary colour (`display-p3 0.506`) against
    13px at full strength (`0.922`); `Back to content` 13px / 600 inside a `MainButton` in a 200px
    container against a bare `<a>` 13px / 400; and the reference's `AnimatedPlaceholder type="error404"`
    images (`/images/placeholders/dark-background/404_bg.png` plus `dark-moving-image/404.png`) plus its
    fixed blurred backdrop have no port counterpart. Upstream
    `packages/twenty-front/src/pages/not-found/NotFound.tsx:21-34` (`StyledBackDrop`, `position: fixed`,
    `backdrop-filter: blur.light`), `:60-66` (`StyledButtonContainer` + `NavigationButton`/`MainButton`),
    `:69-71` (`BackgroundMockPage`). The port's side is the shared placeholder rule
    `rust/crates/front-app/assets/style.css:500-501` and `NotFoundPage`
    `rust/crates/front-app/src/pages.rs:744-754`, which is the app-wide fallback rather than one of this
    lane's twenty routes, so it is left as it is.
11. **The port's header wordmark paints over the page title.** Measured on the landed frames and on the
    direct-hit baseline alike (`utility/nudge-people-baseline-styles.json`, so this is not produced by
    any gate in this cluster): the port's `.header-logo` / `.header-logo-art` svg occupies
    (232.0, 11.5, 84.0, 24.0) while its own `.record-title` occupies (233.0, 16.0, 63.1, 16.0) - the same
    slot, 1.0px apart, so the two render on top of each other and the title reads as doubled glyphs in
    `utility/nudge-{sync-emails,people-baseline}.png`. The reference has no wordmark in that band: its
    page-title chip sits at (233.0, 15.5, 64.1, 16.0) and the header content starts at x 305.1. Owned by
    `rust/crates/front-app/src/layout.rs:998-1001` with `rust/crates/front-app/assets/style.css:305-307`,
    outside this lane.

## Batch I gate verdict (2026-12-03, tree `5d7ad215`)

Five lanes merged, one conflict per ledger file, both resolved as content-preserving unions checked
against the merge base (base 3247 / HEAD 3429 / theirs 3298 → 3480 lines after the marker strip, so
nothing was dropped): `1aaf9513` `feature/workflow-steps`, `3832dc64` `feature/view-copy-parity`,
`49bc50ce` `feature/event-delivery`, `5bba6946` `feature/fe-stub-pages`, `5d7ad215` `feature/re-measure`
(docs and artifacts only — that last merge carries **zero `.rs`**, verified with
`git diff --name-only 5bba6946 5d7ad215`).

Landed code, measured by `git diff --stat b6e0d2bf 5d7ad215 -- rust/crates` (20 files, +6894/−138):

- view duplication — `crates/front-app/src/records.rs` +512: `filter_groups_in_creation_order` (`:1378`)
  and its call site (`:1450`), the emitted-contract artifact pin
  (`:1821`, which reads `rust/parity/view-copy/port-emitted-operations.json` and goes red if a key is
  deleted), `a_copied_filter_keeps_the_group_it_was_recreated_with` (`:2570`);
  `crates/front-core/src/metadata_store.rs` +26 for `RecordViewFilterGroup` and `view_filter_groups`.
- event delivery — `crates/server/src/events/bus.rs` +817 (new: `EVENT_STREAM_CHANNEL` `:23`, the uuid-v5
  channel naming at `:29`, `active_streams_key` `:39`), `events/outbox.rs` +434, `events/registry.rs` +264,
  and the wiring in `crates/server/src/consumers.rs`: `install_relay` inside `register_producers` (`:31`),
  `shutdown_relay` inside `shutdown` (`:107`). This closes #156 and #157.
- frontend stub routes — `pages/core_index.rs` +2034, `pages/onboarding.rs` +1089, `pages/utility.rs` +348,
  declared at `pages.rs:48-49`, mounted through `app.rs`.
- workflow steps — `workflow/actions/exec.rs` +254 (`unsupported_action` now at `:1164`), `live.rs` +709,
  `tests.rs` +463.

Canonical gate on the merged tree:

| leg | result |
|---|---|
| `cargo fmt --all --check` | `FMT_RC=0` |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `CLIPPY_RC=0` in `/tmp/bi-clippy.txt`; genuine — the log shows `Checking` all five crates (`front-ui`, `front-core`, `front-app`, `nudge-core`, `nudge-server`) before `Finished in 1m 09s` |
| `bash rust/tools/test-workspace.sh` | `HARNESS_RC=0`, log `/tmp/bi-harness.log`, runner `/tmp/bi-gate-harness.sh` |

**2,750 passed / 0 failed** across `LEGS=11` `test result:` legs, on isolated database
`nudge_workspace_test_190` with metadata redis `redis://127.0.0.1:6380/15` (that var is exported by the
runner; without it the collection-token db_tests go red in ~0.5s, which is env, not regression).
`STALE_PATH_LINES=0`, so no test binary came from a removed worktree — the harness deliberately ran
against main's own `rust/target` rather than a cloned one. Zero `FAILED` or `panicked` lines in the log.
+71 passed tests over batch H's 2,679, all from the four code lanes' new fixtures and pins; no assertion
was loosened to get there.

**Not yet measured: the row count.** The last full-surface capture on the ledger is batch H's
`api-surface-diff-2026-12-03-batchH-seeded.json` (99 rows / 61 groups, tree `c49c71d8`). Batch I has no
re-measure of its own, so no claim about movement is made here. The re-baseline belongs to the
`feature/differ-fidelity` lane (tracker #187) because 78 of those 99 rows are suspect for instrument
reasons, not product reasons: `rest_metadata/mod.rs:54` mounts the `/rest/metadata/` plane through a
dispatcher prefix the differ's literal `.route("…")` scan cannot see, and its reference legs probe with
GET only, so a POST-only NestJS controller reads as an absent endpoint. Until that instrument is
behaviour-based, a REST count is a lower bound.

Carried open by the lanes that landed in this batch (each already written up in place):

- `rust/FEATURE-PARITY.md:3382-3429` — the seven workflow-engine rows: no `workflowStepWait` persistence
  so an armed `WAIT_FOR_EVENT` can never resume, `delay_action_output` / `form_action_output`
  (`exec.rs:1152`, `:1158`) returning `success({})` beside a wait, epoch-millisecond `resumeAt` against
  the reference's ISO-8601 plus a ignored `delayType`, `assertActionTypeEnabled` declared with no caller,
  and the four action types blocked on a chat-write path, a calendar composer and an LLM provider.
- `rust/UI_PARITY.md:8249` (clusters 1–2), `:8377` (cluster 3), `:8500` (cluster 4) — the frontend rows,
  headed by the missing `coreWorkflows` roots (#186, in flight), the absent `agents` root on `/metadata`,
  the 48px shell band, the unconditional `Filter` button over an empty card
  (`pages/core_index.rs:823` from `:975`/`:1133`), no `ToastContext` provider in `layout.rs`, and the
  `/not-found` page that is not the reference's (982 nodes vs 155).
- `rust/parity/view-copy/COMPARISON.md:152-178` — the child documents select 5/12 and 4/9 of the
  reference fragments, upstream duplicates live record-state atoms while the port duplicates persisted
  rows, and the browser-level duplicate-and-compare was not performed.
- `rust/parity/events/outbox/README.md:70-119` — the delivery rows still unproven two-sided.
- `d78ce011` (the `skipNameField` hazard pins, +153 in `metadata/api/service.rs`) is **not** in this tree;
  it exists only on `origin/feature/obj-field-salvage` and lands in batch K, after the core-workflows
  lane's `service.rs` work merges.

## Batch K gate verdict (2026-12-03, tree `67a2b6ed`)

Four lane merges plus three docs/artifact commits: `b50ad379` the AI runtime block, `3f2c7e53` the
popover-anchor settle fix (lane-side harness 2,674 passed / 0 failed on its own base), `64110048`
`feature/core-workflows` (metadata/api convergence + the `coreWorkflows` root family), `039846b7`
`feature/events-queue` (queue producers, per-consumer webhook key namespacing, outbox relay). The
range is 31 commits over `origin/main` `53e6cf00`; `merge-base --is-ancestor origin/main main` = yes,
so the push leg is a fast-forward, not a force.

Landed code, measured by `git diff --stat origin/main..main -- rust/crates`: 30 files,
**+18,312 / −288**, the largest being `workflow/core_list.rs` +1,604, plus the AI runtime block, the
queue/event layer and the `metadata/api` convergence. The three commits after `59ab276e` (`5cc7c055`,
`67a2b6ed` and this one) carry **zero `.rs`** — verified with `git diff --stat 59ab276e..HEAD -- '*.rs'`
returning nothing, so the clippy leg below still describes the Rust in this tree.

Canonical gate on the merged tree:

| leg | result |
|---|---|
| `cargo fmt --all --check` | `FMT_RC=0`, log `/tmp/bk3-fmt.txt`, re-run against this final tree |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `CLIPPY_RC=0`, log `/tmp/bk2-clippy.txt`, `Finished in 1m 08s` on `59ab276e` (Rust unchanged since) |
| `bash rust/tools/test-workspace.sh` | `HARNESS_RC=0`, log `/tmp/bk2-harness.txt` — **2,949 passed / 0 failed**, no `failures:` line anywhere; largest leg 2,214 passed in 258.81s, DB legs included (the runner supplies `NUDGE_TEST_DATABASE_URL` and `TEST_METADATA_REDIS_URL`) |

What this batch does **not** claim: the API-surface ledger still reads **163 rows / 66 groups**,
measured on `da1faacb` — that number is a floor from *before* these merges, and the re-baseline with
`rust/tools/api-surface-diff.py` against a server built from this tree is owed next. Rows that stay
open after batch K: #203
(`answerToolCall` registration seam), #159 (nine workflow action types + three trigger kinds), #199
(the untracked `crates/server/src/skill/` module), #185/#188 (expired-token envelope on both planes),
#204 (`/app/billing`), #187 (differ route legs), #202 (Filter CTA popover + record-index drag), #208
(twelve auth stub pages), #209 (four missing cell-renderer arms). No row here is closed without a
two-sided capture.

Carried on `feature/core-workflows` and waiting on that branch's merge plus the re-baseline above, so
they stay out of the closed set: **#196** routes the implemented AI roots out of the stub responder into
`crate::ai::dispatch` (`metadata/api/handlers.rs:253-266`, `rust/parity/ai/routing-2026-12-03.md`);
**#154** enumerates the roots the stub responder still answers and pins the public discriminator
(`rust/parity/core-workflows/stub-roots-2026-12-03.md` — five stub rows remain, plus the two
`getPublicWorkspaceDataByDomain` gaps: the missing `workspaceUrls`/`authProviders`/`authBypassProviders`
keys and the reference's origin-less `INTERNAL_SERVER_ERROR`); **#160** seeds the object-create search
surface the way the reference's side-effect handler does (`metadata/api/service.rs:2592`, evidence and the
four open residuals — the missing searchVector GIN index, the extra outbox event, label-change
re-seeding, and the standard-seed multi-row fields — in
`rust/parity/core-workflows/search-vector-seeding-2026-12-03.md`; that branch's
`cargo test -j 2 -p nudge-server --lib metadata::api` leg reads 294 passed / 0 failed).
**#168** is untouched by this lane.


## Post-batch-K sweep, the unlanded-work watch-list, and the #215 dispatch (2026-12-03 ~01:22Z)

`origin/main` = `5e14ed7f`, `git rev-list --count origin/main..main` = 0. Twelve lanes read
`runtimeState: running`. Nothing below is a parity claim; every line is repository state I measured.

- **#214 — unlanded work found by symbol search, not by branch ancestry.** `.worktrees/core-workflows`
  sits at `0380dff7`, which `git branch --merged main` reports as merged (10 of 16 worktrees said the
  same while dirty — that signal proves nothing about their contribution). But
  `git -C .worktrees/core-workflows diff --stat -- rust/crates` reads
  `workflow/core_list.rs | 458 ++++-` = **434 insertions / 24 deletions, uncommitted**: the
  reference-wording argument validation (`OPERANDS_REQUIRING_VALUE`, `render_literal`, `validation_at`,
  `enum_value_missing`, `enum_non_string`, `non_integer`, `not_an_object`, `required_field`,
  `undefined_field`) and the five `CoreWorkflow*` type declarations. main contains
  `CoreWorkflowOrderByField` and **none** of those symbols. Backed up to
  `/tmp/salvage-core-workflows-core_list.patch` (562 lines). #186 cannot close without it: if the
  lane's next callback does not carry the commit, land the patch on `feature/core-workflows` in batch L.
- **#215 — new lane `e6dd969e`, branch `feature/rest-app-routes` off `5e14ed7f`.** Owns
  `crates/server/src/routes/mod.rs`, new `routes/rest_app/**`, `rust/parity/rest-app-routes/**`. Scope
  is the REST route family the record dispatcher swallows, already anchored at
  `rust/FEATURE-PARITY.md:2067-2068`: `/rest/sdk-client/metadata`,
  `/rest/sdk-client/{applicationId}/{moduleName}`, `/rest/front-components/{id}`,
  `/rest/front-component-shared-dependencies/{applicationId}`,
  `/rest/ai-front-components/drafts/{id}` (+ `/preview-error`), and the surviving SPA-shell row
  `/application-registration-claim/github/callback` whose named cause is `owns_api_path`
  (`crates/server/src/routes/mod.rs:124`) knowing only the six `API_PREFIXES` at `:30`. Fenced off
  `rest_metadata/**`, `query/entry/**`, `ai/**`, `metadata/**` and both ledgers — a needed change in a
  fenced file comes back as a report, not an edit.
- **Registration-file collision removed.** `feature/app-billing` (`d7d2833d`, untracked
  `crates/server/src/app_billing/`) was the other writer of `routes/mod.rs`. It now registers inside its
  own module and hands me the exact `.nest()` / prefix line in `rust/parity/app-billing/HANDOFF.md`.
  One owner per wiring file — two lanes waiting on each other is how a batch ends at zero commits.
- **The differ's round 2 is not on main: `git merge-base --is-ancestor b21fc177 main` = FALSE.** That
  commit is `+780` in `rust/tools/api-surface-diff.py`, `+973` in its capture, `+164` in the generated
  region of this file, and `+7` in `rust/tools/differ-fidelity-run.sh`. It has to merge in batch L
  **before** the next ledger re-baseline, otherwise #213 measures the batch K tree with the instrument
  that still has the blind spots. Its `UI_PARITY.md` edit lands inside the generated markers, so this
  hand-written region is reconciled by hand at merge time, never with `--theirs`.
- **`/webhooks/cloudflare` was an instrument artifact, not a port extra** — the upstream `@Post([...])`
  declares two paths and the old scan kept the first literal, so `refDeclared` moved 93 → 101 and any
  earlier route-extra count that included this path is stale.

### Differ round 2 landed as tooling only (2026-12-03 ~01:24Z)

`rust/tools/api-surface-diff.py` (+1,131/−121 over the batch K version) and `rust/tools/differ-fidelity-run.sh`
came off `feature/differ-fidelity@b21fc177`; the file-level history proves the pick is not a revert —
`git log --oneline 5d7ad215..main -- rust/tools/api-surface-diff.py rust/tools/differ-fidelity-run.sh`
is empty while the branch has 3 and 1 commits on them, so the branch version is a strict superset.
`rust/tools/probe-sort-after-chip.mjs` was **not** taken (main-side commits 1, branch-side 0 — it is
`1f4b99eb`/`3f2c7e53`, the popover-anchor capture). `python3 -m py_compile` on the differ passes.

What the instrument now sees that it could not before: the NestJS verb decorators that declare two paths
(`refDeclared` 93 → 101, so `/webhooks/cloudflare` stops being a false port extra), the `format!`-built
dispatcher paths, credentialed + method-aware REST legs (`probed` 56 → 84), and a response-framing leg.
Its own snapshots (`api-surface-diff-2026-12-03-batchJ-routes.{json,md}`, `differ-fidelity-probe-2026-12-03.json`,
`differ-fidelity-dispatch-fixture.rs`) are evidence from the **pre-batch-K** build (`5d7ad215`-lineage) and are
filed as such; the generated region of this file and `FEATURE-PARITY.md` were deliberately NOT merged from
that branch (its snapshot carries 0 of the hand-written batch verdicts and its numbers describe an older
build). #213 / #215 must re-run the differ against a server built from the current tree.

### Differ round 3: the runner no longer writes this file by default (2026-12-03, main `4706b6e6`)

`feature/differ-fidelity` moved again after `c761c1e2` — top commit `237c7c09` (08:28:44 +0700, pushed),
16 added lines in `rust/tools/differ-fidelity-run.sh` and nothing else. It separates the two ledger
targets: the generated block now goes to `$OUT/api-surface-diff-$RUN_LABEL-ui-parity-block.md`, seeded
with the `BEGIN`/`END GENERATED` markers so `sync_ui_parity` replaces rather than appends, and only
`SYNC_UI_PARITY=1` aims it at `rust/UI_PARITY.md`. That closes the collision that made a run against a
lane tree look like a measurement of the merged one. Landed as tooling only: `bash -n` passes, and the
`UI_PARITY_MD` hook it sets was already honoured by the landed python at
[rust/tools/api-surface-diff.py:2680](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/tools/api-surface-diff.py#L2680).

Measured and rejected in the same pick: the branch's `rust/tools/probe-sort-after-chip.mjs` differs from
main's copy, which came from the re-measure lane (`1f4b99eb`), so taking it would have reverted that lane.
The branch's own `rust/UI_PARITY.md` blob is 8,724 lines against main's 8,808 and carries **0** of the
hand-written batch verdicts — its ledger is still the pre-batch-K snapshot, so the rule from the section
above stands: tools and evidence from that branch, never its shared doc.

Still open, unchanged by this commit: the generated region at
[rust/UI_PARITY.md:6371-6468](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L6371)
(163 rows / 66 groups) describes `da1faacb`, not `origin/main`. #213 owns the re-baseline, and it now has
to re-run the differ against a server built from the current tree with the artifact default in place.

### #214 is now committed, but not yet proven (2026-12-03 ~08:35 +0700)

The section above recorded the `core_list.rs` validation slice as **uncommitted**; the lane has since
committed it as `abc453ff` "Align the coreWorkflows validation wording with the live reference"
(08:31:22 +0700, local branch only — `merge-base --is-ancestor abc453ff main` = FALSE). The three symbols
the sweep listed as missing are now on the branch and still absent from main: `OPERANDS_REQUIRING_VALUE`,
`render_literal`, `enum_value_missing` (one file each). `/tmp/salvage-core-workflows-code.patch` is no
longer the only copy of that work.

The branch's real scope is **2 files**, measured against its own merge-base `0380dff7`
(`git diff --name-only 0380dff7 abc453ff`):

- `rust/crates/server/src/workflow/core_list.rs` — reference-wording argument validation, +517 vs main.
  Main has not touched this file since the base (0 commits), so it is checkoutable verbatim.
- `rust/crates/server/src/metadata/api/selection.rs` — a 4-line additive refactor that lifts the
  did-you-mean helper into `pub(crate) fn enum_suggestion_from(word, options)` so the validation code can
  pass an arbitrary option list ([selection.rs:11762](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/selection.rs#L11762)).
  **Not checkoutable**: main moved this file after the base (`7f4ad531`, union members), so landing it
  means applying the one hunk (`git diff 0380dff7 abc453ff -- … | git apply -3`). Measured non-overlapping:
  `7f4ad531` edits `:225/:2615/:2942/:15766`, the lane hunk sits at `~11746`.

Verification gap, stated rather than assumed: the lane's own leg `/tmp/cw-lib-full.log` (88 KB, 08:31)
reached 972 `... ok` and never printed a `test result:` summary — and it contains **0** lines for
`workflow::core_list`, so the tests for the code this commit adds have not been observed passing. Its 4
reds are all `metadata::api::service::db_tests::…current_user…` (4 fixtures unrelated to this diff) and
are still unattributed — main-side/env versus lane-side needs one measured run on the merged tree. The
lane is still live (`/tmp/nudge-target-core-workflows/debug/nudge-server`, pid 82687, ~26 min), so this is
a work-in-progress log, not a verdict.

Salvaged before this note: the lane's untracked `rust/parity/workflow-roots/` evidence (29 files, incl.
`2026-12-03-argument-surface-probes.json` and `2026-12-03-diff.json`) copied to
`/tmp/salvage-core-workflows-evidence-2/`. Batch L takes this slice only after the `workflow::core_list`
tests and those 4 reds are measured on the merged tree.

Tip moved while this was being written: `feature/core-workflows` is now `5829214e` (08:31:45, "Record the
coreWorkflows two-sided capture and the port-only populated case") on top of `abc453ff`. The code delta is
unchanged at the merge-time measure `git diff --stat main feature/core-workflows -- <the two files>` =
`core_list.rs` +517 / `selection.rs` 6 lines, so re-read the tip again at merge rather than trusting `abc453ff`.

Same sweep found the differ lane still mid-edit: `.worktrees/differ-fidelity` has **64 insertions / 21
deletions uncommitted** in `rust/tools/api-surface-diff.py` (hunks in `parse_port_metadata` `:642/:720`,
`PLURAL_ARGS` `:933`, `render_ledger` `:1373/:1404`, `main` `:2291`) plus 2 live processes on
`/tmp/nudge-target-differ-fidelity`. That is instrument work, not landed work — copied to
`/tmp/salvage-differ-uncommitted.py.patch` (140 lines) and deliberately NOT merged into `4706b6e6`.
No worktree is cleanable right now: differ is dirty+busy, core-workflows is busy, and every other tip
still carries unlanded or unverified paths.

### Batch K re-baseline applied to the generated block, with one known-false family (2026-12-03 ~08:40 +0700)

The generated region above is now the `2026-12-03-batchK` measurement: **88 rows / 50 groups** (it was
99 / 61). Source: `feature/re-measure-batchK@7e5d7819` "Re-baseline the API-surface ledger on the batch K
tree", which delivered the block as `rust/parity/backend/HANDOFF-UI-PARITY-BLOCK.md` and edited **no**
ledger file — `diff` of the two generated regions before the swap was empty, so the swap is exactly the
handoff payload, markers included. The run describes this tree because
`git diff --name-only 7a32c708..HEAD -- rust/crates` = 0 files: batch K's tip is the code the port server
was built from, and only docs/tools moved afterwards.

**One family in the new block carries false cause text and must not be repeated.** The
`unvalidated unions` bullet (3 rows) says `PageLayoutWidgetPosition` and `WidgetConfiguration` "are
declared with an empty member list" and `CommandMenuItemPayload` "is absent from
`rust/crates/server/src` entirely". All three are wrong on the current tree: every one of them has
members in `UNION_REGISTRY` at
[rust/crates/server/src/metadata/api/selection.rs:2620](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/selection.rs#L2620)
(`CommandMenuItemPayload` 2 members, `PageLayoutWidgetPosition` 3, `WidgetConfiguration` a long list),
declared by `7f4ad531` / `#206`, which is an ancestor of the measured batch K tree. The `&[], &[]` the
bullet points at (`:697`, `:885`) is the object-field entry in `TYPE_REGISTRY`, not the union's members.
Root cause is in the instrument, not the port: `grep -n UNION_REGISTRY rust/tools/api-surface-diff.py`
returns **nothing** — the union leg parses `TYPE_REGISTRY` only, so it cannot see members it never reads.

The row itself is not withdrawn: the live probe inside it (unknown `... on Nope` type condition —
reference rejects the condition, port answers a field error against the union) is a real behavioural
divergence and stays open. What changes is the attribution — it is an error-shape divergence, not a
missing-declaration one. Fix belongs to the tool: parse `UNION_REGISTRY`, correct the note text, re-run;
a hand edit to the generated region would be overwritten by the next `sync_ui_parity`.

### What the batch K re-baseline actually attributes (2026-12-03, main `a7e1f1b4`)

The evidence landed as 6 artifact files (`rust/parity/backend/api-surface-diff-2026-12-03-batchK*.{json,md}`,
`HANDOFF-UI-PARITY-BLOCK.md`); the merge touched no ledger file. Two numbers in the narrative need the
report's split, because a single 163 → 88 reads as batch K's achievement and it is not
([api-surface-diff-2026-12-03-batchK.md:36](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/backend/api-surface-diff-2026-12-03-batchK.md#L36)):

| window | commits | instrument | rows |
| --- | --- | --- | --- |
| `da1faacb → b6e0d2bf` (batches E–H) | 71 | 4 differ commits | 163 → 99 |
| `b6e0d2bf → 7a32c708` (batches I–K) | 60 | byte-identical | 99 → 88 |
| batch K alone `53e6cf00 → 7a32c708` | 31 | byte-identical | **no net movement** |

Corrections this run forces on previously quoted verdicts:

1. **The 11 closed expired-token rows are an environment effect, not parity.** The battery's case no
   longer reaches the expiry branch, so "error battery 42/0" must not be read as expiry-path parity
   ([report §3, §9.3](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/backend/api-surface-diff-2026-12-03-batchK.md#L50)).
   Re-derive the mint from a real `/auth/tokens` claim shape, then re-open and re-measure. Handed to #219;
   this re-opens the row family #185/#188 was credited with.
2. **38 `route-missing` rows are measurement gaps, not divergences.** The port mounts `/rest/{*path}`, so a
   200 from the port proves nothing about a typed route; the tool keeps them in `totals.measurementGaps`.
   Exactly one is real: `missing-route:/application-registration-claim/github/callback`
   ([routes/mod.rs:32](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/routes/mod.rs#L32)) — #215's
   premise, now measured rather than inferred.
3. **The 2 new rows are instrument-side and are expected to vanish on the next run**: the `/webhooks/cloudflare`
   false extra and the harvested `/{*path}` catch-all. Both depend on the round-2 tooling (`c761c1e2`)
   being an ancestor of the measured tree — which it now is on main, so the next re-baseline should show
   88 → 86 with zero product change.
4. **`coreWorkflows` remains unmeasured**, not clean: the differ's port core leg does not read
   `CORE_ROOT_FIELDS` or the dispatch arms, so the family cannot move in the ledger at all (§6.1) → #218.
5. The `unvalidated unions` cause text is false on the measured tree (see the section above) → #217.

Still-open real divergences after this run, per §9.6: 1 GitHub application-registration callback route,
6 port-only core roots (`FileWithSignedUrl`, `FileUploadTarget`, `Boolean!`, `Workspace!`,
`[RecordPermissionsResult!]!`, `SearchResultConnection!`), 3 unions without validated members,
39 port-only REST routes (3 of them `/auth/impersonate*`), and the `/metadata` introspection design
difference.

### Largest loss risk right now: the unmounted WAIT/wake-up pipeline in the wf-actions worktree (2026-12-03 ~08:52 +0700)

`feature/wf-actions` reads **0 commits over main** (its tip `59ab276e` is an ancestor, a docs commit that
already landed) — which is exactly why an ancestry-based sweep would call this lane finished. It is not:
`.worktrees/wf-actions` carries 7 uncommitted paths, +433/−43 across 5 modified files plus **2,036 lines in
two brand-new modules**, and 0 live processes on `/tmp/nudge-target-wf-actions`.

- Modified: `workflow/queue.rs` (+299), `workflow/actions/exec.rs` (+118), `workflow/actions/live.rs` (−30/+),
  `workflow/repository.rs` (+14), `workflow/runner/execute.rs` (+15).
- New and **not mounted**: `rust/crates/server/src/workflow/pending_wake_up.rs` (1,244 lines) and
  `rust/crates/server/src/workflow/wake.rs` (792 lines). `grep -n "mod pending_wake_up\|mod wake"
  rust/crates/server/src/workflow/mod.rs` = no match, and the diff adds no such declaration either, so the
  crate does not compile these files at all — nothing about them is verified, not even that they build.

What they are for (read from the public surface): the WAIT step's resume path —
`arm_run_wait`, `build_event_wake_job`, `schedule_event_wake_ups`, `resolve_answer_wake_ups`,
`readable_wake_event`, `resumed_step_output` / `event_not_found_output`, plus a `PendingWakeUpRow` store
with `compute_pending_wake_up_retry_delay_ms`, `pending_wake_up_delay_ms`, `parse_js_date_ms` and
`iso_from_millis`. That is the mechanism #159 needs for the step types that currently fall through to
`system_failure`, and it is also the missing half of the queue cluster (#151/#166).

Salvaged to `/tmp` before this note: `salvage-wf-actions-code.patch` (20,919 bytes, 606 lines) and
`salvage-wf-actions-untracked/workflow/{pending_wake_up.rs,wake.rs}`. This worktree must NOT be cleaned
despite showing an idle target and a "merged" tip; if the disk squeeze forces a decision, the patch and
copies are the recovery point. Landing it is not a merge — it needs the module declarations, a compile, and
its own test leg, so it enters batch L only as a wired slice or stays with its lane.

### Fleet cut to 5 sessions: what was preserved, what was lost, and one self-inflicted blocker

The user capped concurrent lane sessions at five because nineteen worktrees each carrying a cloned build
target took free space from 33 GiB to 18 GiB in about an hour. Thirteen sessions were stopped and their
`/tmp/nudge-target-*` caches removed; disk is back to roughly 64 GiB. Nothing was deleted before its
content was committed on the lane's own branch and verified present on `origin`, so every reclaimed lane is
re-openable with `git worktree add` plus a `cp -Rc` re-warm from `rust/target`.

Tips each reclaimed branch carries, in case a later reader needs the code and not the checkout:
`feature/app-billing` `f0eed9a9` (the `app_billing/` module split with `charge.rs`, still unwired),
`feature/auth-flow-pages` `f2ad9214` (then `ac4e496b` after the lane revived), `feature/wf-actions`
`b145c7f9` (the 2,036-line WAIT/wake-up pipeline now committed but still missing its `mod` declarations,
so it has never compiled), `feature/record-drag` `0148ccba`, `feature/shell-cluster` `8c92d847`,
`feature/app-behavior` `6f2f1aeb`, `feature/skill-plane` `86cab969`, `feature/metadata-events` `f24b860d`,
`feature/toolcall-seam` `27c8e07e`, `feature/union-configuration` `81e013f7`, `feature/differ-fidelity`
`31a0a75d`, `feature/cell-renderers` `4508bd05`. Each of these is a WIP snapshot, not a verified slice:
none of them ran the canonical gate, and a WIP commit must be reviewed before it enters a batch.

Two things went wrong and both still affect readings:

1. The reclaim script selected processes to spare with `for k in $KEEP`, and zsh does not word-split an
   unquoted variable, so the keep-list never matched and the SIGTERM also hit the compilers of the five
   lanes that were supposed to keep running (`core-workflows`, `events-queue`, `meta-converge`). Any gate
   or harness output produced in that window is not trustworthy — a killed build emits misleading reds.
   All three were told to re-run the leg they were on. Do not read a red from that window as a regression.
2. `stop_chat_session` does not keep a lane stopped. `skill-plane`, `union-configuration` and
   `auth-flow-pages` each re-created their worktree and kept committing within minutes, and
   `auth-flow-pages` landed a newer tip than the snapshot. Stopping is therefore not a disk lever; only
   removing the target directory is, and that is safe only while the lane is genuinely idle.

### The next re-baseline is 76 rows / 49 groups, and it is an instrument change, not progress

The re-measure lane produced a second measurement before it was reclaimed
(`feature/re-measure-batchK`, artifacts copied to `/tmp/re-measure-round2/`): **76 rows collapsed into 49
groups**, against the 88 / 50 published above. The difference is entirely measurement. The lane ran the
differ from `feature/differ-fidelity`, whose `rust/tools/api-surface-diff.py` is +162/&#8209;30 over main, and
that version resolves port-only REST paths by re-probing them with every method the port registers instead
of trusting a single GET. It clears 31 paths it now calls instrument artifacts and leaves 37 `route-extra`
plus 15 `route-missing`.

So two corrections to what is written above and in `rust/parity/RESUME-2026-12-03.md`:

- The claim that the differ entry is closed and needs no further tooling merge is wrong. `feature/differ-fidelity`
  goes back onto the batch L merge list, and merging it is expected to move the ledger 88 to 76 with zero
  product change. Any statement that batch L closes twelve divergences would be false.
- Task #217 stays open. The round-2 report still says `CommandMenuItemPayload` is "absent from
  `rust/crates/server/src` entirely", which is untrue: the union and its members are declared in
  `UNION_REGISTRY` at `rust/crates/server/src/metadata/api/selection.rs:2620`, and the report also still
  quotes the empty member lists from the `TYPE_REGISTRY` field entries at `selection.rs:694` and
  `selection.rs:881`. The union leg reads `TYPE_REGISTRY` only, so it cannot see the declaration.

### Batch L partially landed: five lanes merged, one reverted on a hard blocker, three deferred

Merged into `main` locally, in order, each keeping main's ledger rather than the lane's stale snapshot:
`feature/shell-cluster` (`764aaf84`), `feature/cell-renderers` (`1d7cd3ad`), `feature/record-drag`
(`139397ab`), `feature/auth-flow-pages` (`f92afcb3`), `feature/skill-plane` (`023a22d0`). None of these
branches ran the canonical gate before I merged them, so the batch gate is what decides whether they stay.
The fmt leg is green after two format-only commits (`67131ab5` for `record_order.rs`, `b337b37f` for the
`skill/` module, which carried 33 rustfmt diffs). The merged Rust files contain no comments and no
`TODO`/`todo!`/`unimplemented!` markers, measured over the 20 `.rs` files in `004c0d0e..HEAD`.

`feature/app-billing` was merged and then reverted (`3c848de8`) because the module does not tokenize.
`rust/crates/server/src/app_billing/charge.rs:610` and `:613` contain `"{\"message\":\"Forbidden resource\""`,
where `\"` closes the string literal instead of escaping a quote, so rustfmt stops with
`unknown start of token` and the crate cannot resolve `mod charge`. That is proof the file was never
compiled, and the deletion of `rust/crates/server/src/routes/discovery/billing.rs` that came with it would
have removed a working route mount. #204 stays open, the work remains on `feature/app-billing`
(`f0eed9a9`), and a lane has to fix the escapes and compile before it lands.

Deferred, all three because a running lane owns the file they touch, not because of merge conflicts:
`feature/toolcall-seam` (`ai/answer.rs`, `query/entry/graphql.rs` — owned by error-code-transport and
core-workflows), `feature/union-configuration` (`metadata/api/selection.rs` — owned by core-workflows and
events-queue), `feature/metadata-events` (`events/outbox.rs`, `metadata/api/events.rs` — events-queue is
editing that module right now). They merge after their owners land.

Measurement is blocked by the same thing that blocked the earlier re-baseline: the server answering
`:3000` is `/private/tmp/nudge-target-envelope/debug/nudge-server`, a binary whose target directory no
longer exists, so it cannot be attributed to any commit. No parity claim about the merged batch is made
until a server built from this tree answers the probes.

### The batch L gate found unwired code in two of the five merged lanes

The canonical clippy leg (`cargo clippy -j 2 --workspace --all-targets -- -D warnings`) ran red on the
merged tree with six findings, all inside code batch L brought in. Two separate problems, and only one of
them is a typo.

1. `crates/front-app/src/record_index.rs:5571` had `metadata_field("cell", *field_type)` where the
   argument is already reachable by deref coercion (`clippy::explicit_auto_deref`). Fixed by dropping the
   `*`. That line came from the cell-renderers lane (`4508bd05`), which never ran a clippy leg.
2. `crates/front-app/src/record_order.rs` carried five `dead_code` errors: the type alias `RecordPosition`
   and `record_positions`, `row_destination_index`, `compute_new_position_of_dragged_record`,
   `compute_dropped_record_position`. `front-app` is a binary crate, so `pub` does not keep an item alive:
   nothing outside the module's own `#[cfg(test)]` block ever called them. `record_index.rs:117-120`
   imports only `get_order_by_field_for_object`, `turn_sorts_into_order_by`, `RecordSortField` and
   `ViewSortDirection`, and a search of every front-app source for a drop handler turns up only the
   file-attachment dropzone (`file_field.rs:331-348`) and a dashboard string. The record-drag lane ported
   the position arithmetic and its unit tests and stopped there.

The drag helpers came out of main rather than getting an `#[expect(dead_code)]`, because a silence
attribute is how an unfinished feature survives a review. The whole slice stays intact on
`origin/feature/record-drag` at `0148ccba` (helpers at `record_order.rs:260-344`, the ten tests that
exercise them at `:774-888`), and task 221 owns landing it again with a real consumer.

Before deleting anything I checked whether the behaviour even exists upstream, since a lane-invented
feature should be withdrawn instead of wired. It is real: the reference container's own front bundle
(`/app/packages/twenty-server/dist/front/assets`, 1,709 chunks) contains 169 `dragstart`, 152 `dragover`,
164 `dragend`, 92 `dataTransfer` and 196 `draggable` literals. What is *not* proven is the record-index
case specifically: which rows the reference marks draggable, whether a drop writes the position field
eagerly or optimistically, and what the mutation payload looks like. That is task 216's capture, so the
restoration of the helpers is blocked behind it rather than guessed at.

Consequence for the ledger: no drag/reorder parity claim may be written for the port at any point in this
batch. The record grid has order-by derivation from POSITION metadata (`record_order.rs:201`,
`:242-243`) but no row drag, so the interaction is absent, not merely divergent.

### The generated block now carries the round-3 measurement, and it is still a batch K number

`rust/UI_PARITY.md`'s generated section was replaced with the round-3 block from
`origin/feature/re-measure-batchK-r2` (`c7340d88`): **73 rows / 46 groups / 0 measurement gaps**, against the
estimate of 76 / 49 recorded above. Artifacts: `rust/parity/backend/api-surface-diff-2026-12-03-batchK-round3-{ledger.md,json}`.

The three rows that moved since round 2 are the union rows, and they moved for the reason predicted here:
`56da1ffe` made the differ read `UNION_REGISTRY` before falling back to `TYPE_REGISTRY`
(`rust/tools/api-surface-diff.py:2404-2416`, and the parse at `:648-662`). Verified against this tree without
a server: `parse_port_metadata()` returns three unions with their members — `PageLayoutWidgetPosition` with
`PageLayoutWidgetCanvasPosition`, `PageLayoutWidgetGridPosition`, `PageLayoutWidgetVerticalListPosition`
(`selection.rs:2631`), `CommandMenuItemPayload` with two members (`:2621`), `WidgetConfiguration` with 29
members (`:2645`) — while the same three names have empty `children` in `TYPE_REGISTRY`, which is exactly why
the old leg reported them as unvalidated. Task 217 is therefore closed on the tooling side.

What the number is *not*: it is not a batch L measurement. Round 3 probed the batch K tree at `56da1ffe`, and
main has since taken five lane merges touching 30 files under `rust/crates`. The 73 stands as the previous
baseline; the batch L re-measure has to run against a server built from this tree before any row count here
describes the code that is on `main` today.

### Fleet state at the batch L gate, and what was cleanable

The standing instruction is to remove a lane's worktree once its work lands, so each of
the eight worktrees was measured rather than assumed. None is removable this turn: every
one carries paths that exist nowhere else.

| worktree | branch tip vs main | uncommitted paths |
| --- | --- | --- |
| app-billing | 1 ahead | 4 (`app_billing/{charge,credits,mod,throttle}.rs`) |
| auth-flow-pages | 2 ahead | 20 |
| core-workflows | 5 ahead | 0 |
| differ-fidelity | 6 ahead | 1 (`rust/tools/api-surface-diff.py`) |
| error-code-transport | 4 ahead | 10 |
| events-queue | 6 ahead | 1 (`events/gate.rs`) |
| meta-converge | 3 ahead | 0 (its two handoff docs are now committed as `65ca0f45`, pushed) |
| rest-app-routes | tip merged, 0 ahead | 4, including the untracked `routes/rest_app/` tree |

`feature/rest-app-routes` is the trap in that table: `git merge-base --is-ancestor` says
merged, yet the route family the task needs is sitting untracked in its worktree. An
ancestry check alone would have justified deleting both branch and worktree and lost the
slice, so the row is closed only when `rest_app/` is committed and landed.

`feature/differ-fidelity` was checked the same way and read the opposite: `git diff main
feature/differ-fidelity -- rust/tools/api-surface-diff.py` is 2 insertions / 67 deletions,
and both insertions are the older form of the selftest summary string. Its tooling is
already in main, so the `op-unpublished` leg added here at `ef2dcd36` cannot collide with it.

Two claims close on that measurement. Task #187 (behaviour-based differ route/root legs,
then re-baseline) is done: the legs landed at `56da1ffe` (+162/-30 in the differ) and the
re-baseline is the installed pair `rust/parity/backend/api-surface-diff-2026-12-03-batchK-round3-{ledger.md,json}`.
Task #218 is half done and stays open: the instrument now reads
`const CORE_ROOT_FIELDS` at `rust/crates/server/src/query/entry/graphql.rs:3573` against
the `field_entry` set and pins it in `fidelity_selftest()` (6 roots read, 1 unpublished =
`coreWorkflows`), but no artifact on this tree contains that row until the differ is
re-run against a server built from batch L.

Capacity, because it bears on how to read the gate: seven lane sessions were running
`cargo` concurrently against the canonical gate, so any red in this batch's harness leg has
to be attributed to contention before it is attributed to a commit. Disk went the same way
- 38 Gi free with six builds in flight is an ENOSPC event waiting to happen, so the idle
`debug/incremental` trees of `auth-flow`, `core-workflows` and `error-code-transport` were
pruned after confirming each held zero `.cargo-*` lock handles. That is a regenerable cache
only: no `deps/`, no binary, no worktree, and free space back to 46 Gi.

### Correcting an earlier claim: the `WidgetConfiguration` typename resolver is not on main

A prior note recorded the union-configuration sub-lane as landed, listing
`widget_configuration_typename` alongside `UNION_REGISTRY`. Measured against the tree, only
half of that is true. `UNION_REGISTRY` exists at
`rust/crates/server/src/metadata/api/selection.rs:2620` and is read at :11452, :11467 and
:11481, which is what task #206 closed. `widget_configuration_typename` is absent from every
`.rs` file under `rust/crates`, and the only `widget_configuration` symbols on main belong to
a different slice entirely - `page_layouts.rs:128` `unsupported_widget_configuration_type`,
:252 `validate_widget_configuration`, and `dashboard.rs:1213` `default_widget_configuration`.

The resolver lives, unmerged, on `feature/union-configuration@f0148ed1`, whose delta against
main is 8 files: `selection.rs` +96, `dashboard.rs` 1 line, and the union evidence set under
`rust/parity/union-configuration/` (HANDOFF, README, `captures/reference.json`,
`captures/port-before.json`, the probe and the seeder). Both commits there are labelled WIP /
evidence snapshots produced at the 5-session cap reduction, so the slice is preserved but not
gate-verified.

Consequences recorded so the next wave does not inherit the wrong picture: #207 stays open,
the batch L gate does not cover that `selection.rs` region, and the branch is the merge
candidate for batch M rather than something to re-port. The `service.rs` `project()`
type_condition pruning it hands off is still owned by the core-workflows lane, which is
running with 5 unmerged commits of its own.

### What the `rest_app/` slice actually contains, so its loss would be measurable

`.worktrees/rest-app-routes/rust/crates/server/src/routes/rest_app/` is untracked and holds
five modules - `mod.rs` (the `.route(...)` table), `front_components.rs`,
`ai_front_components.rs`, `application_registration_claim.rs`, `sdk_client.rs` - plus the
two wiring lines that mount it, `routes/mod.rs:12` `pub mod rest_app;` and
`routes/mod.rs:86` `.merge(rest_app::routes())`. None of it is reachable from any commit, so
the `feature/rest-app-routes` ancestry check that reads "merged" is exactly the wrong signal
for task #215.

The lane owning it is running, so it was deliberately not committed from here: a snapshot
taken mid-edit would freeze a half-written module onto the branch. The row stays open until
the slice is committed on its own branch and passes a gate leg.

### Task #216 is asymmetric, and the branch shows exactly how far

`feature/app-behavior` (23 files, `+14201 -0`, all under `rust/parity/`, zero `rust/crates`
paths) carries the harness for the app-behavior captures: `tools/build.sh`, `tools/serve.sh`,
`tools/capture.mjs`, `tools/diff.mjs`. Its capture set is not a pair per surface — the port leg
has eight (`port-light--{command-menu,add-column-dialog,drag-column,focus-cursor,side-panel,
toast-inapp}.png` plus `port-dbg` and `port-sp-test`), the reference leg has one surface in
four states (`smoke-ref-cmdmenu{,-default,-filter,-typed}`).

So command menu is the only behaviour with both sides, and that is the row that may be compared.
Dialog, side panel, toast, column drag and cursor/focus have a port capture with nothing to
compare against, which per the standing rule certifies nothing. The lane that resumes #216 needs
the reference legs for those five surfaces, produced by the same `capture.mjs` against
`127.0.0.1:3001`, not new tooling. The branch is mergeable without a Rust leg because it
touches no crate, which is why it sits first in the batch M queue for evidence rather than code.

The lane then reported itself finished and gate-green, and the report does not survive contact with
the repository. The four commits it named as its deliverable (`1e3c89f0`, `cda15ff4`, `d7d62036`,
`7f907654`) are not objects in this repository at all — `git cat-file -t` fails on every one, and
`git log --all --grep app-behavior` finds only the two commits that do exist plus the two ledger rows
about them. `git reflog show feature/app-behavior` has three entries total: branch creation from
`6d99f254`, then `8b178531` (tooling + reference command-menu smoke), then `6f2f1aeb`, whose own
message reads "WIP snapshot 2026-12-03: preserve lane work at the 5-session cap reduction (not
gate-verified, not for direct merge)". The report also cites `UI_PARITY.md:6580` on the branch as
carrying its residual section; `git show 6f2f1aeb:rust/UI_PARITY.md | grep app-behavior` returns
nothing, and the branch's ledger is 473 lines *behind* main's. Its worktree `.worktrees/app-behavior`
does not exist and no second worktree path for it appears in `git worktree list`. So no claim from
that report may be carried: the four residuals it said it closed stay open, and the branch is
evidence to land, not a verified slice.

Two practical facts for whoever resumes it. The reference token the captures were seeded with
(`/tmp/auth-flow-ref-token.json`) now answers `UNAUTHENTICATED` on `/graphql` for `currentUser` —
measured, not assumed — so the reference legs start with `rust/tools/mint-reference-token.py`. And
`tools/capture.mjs` takes `--origin --token --behaviors --reps --theme --side --label --out`, so the
five missing reference legs need no code change, only a run against `127.0.0.1:3001` with the
`Host:` of the reference workspace.

A second report then re-inflated the same claim: it stated "4 of the 5 behaviours have complete
two-sided captures" and pointed at `rust/parity/app-behavior/reference/2026-12-03-{wake-updatedat,
command-menu,stale-cache,wake-race}/` behind commits `85d958d8` and `23b9956e` on a tip `742d2b18`
of a branch `feature/app-behavior-2`. Measured at 10:12 the same morning, none of it is in the
repository. `git cat-file -t` returns `fatal: Not a valid object name` for all three shas, no
`feature/app-behavior-2` ref exists (`git merge-tree` answers "not something we can merge"), and
`feature/app-behavior` still sits at `6f2f1aeb` from 09:03:18 with the same three-entry reflog.
`git ls-tree -r --name-only feature/app-behavior -- rust/parity/app-behavior` lists 23 paths, and
every capture among them is either `captures/port-*` or `captures/smoke-ref-cmdmenu-*`: there is no
`reference/` directory and no `2026-12-03-*` directory anywhere on the branch, and `main` carries
zero paths under that prefix — so the tooling itself is still unlanded, not just the evidence. The
count that the tree supports is one two-sided behaviour (command menu) out of six port captures, and
`127.0.0.1:3001/healthz` answers 200 right now, so the missing legs are runnable today.

### Workflow action types, counted off the dispatcher on main

The workflow-steps lane reported its two new arms from its own worktree and never merged.
Checked against the tree instead of the report: `daac885d` is an ancestor of `main` and
`git diff main daac885d -- rust/crates/server/src/workflow/actions/` is empty, so that slice
is already here and there is nothing to merge from it.

Counting `pub enum WorkflowActionType` (`workflow/actions/action_type.rs:8`) against the arms
of `run_step` (`workflow/actions/live.rs:785`, fall-through at `:811`) gives the real number:
**23 variants, 16 dispatched, 7 fall through to `system_failure`** — `Code`,
`LogicFunction`, `McpTool`, `SendChatMessage`, `CreateCalendarEvent`, `AiAgent`, `Classify`.

`WaitForEvent` runs through `run_wait_for_event` at `live.rs:531` and `PickRecord` through
`run_pick_record` at `live.rs:620`, both reached from the dispatcher at `:809` and `:810`,
with the plan builders at `exec.rs:1624` and `:1733`. Of the seven left, two (`Code`,
`LogicFunction`) cannot be ported without the sandbox decision the user owes (#159 (a)), two
depend on surfaces other lanes own (`AiAgent` on the `answerToolCall` seam #203, `McpTool` on
the MCP client), and three (`SendChatMessage`, `CreateCalendarEvent`, `Classify`) need their
own record writes and are the portable part of the block.

### What `feature/wf-actions` really closes of #220

The branch is 9 files, `+2387 -45`, all under `rust/crates/server/src/workflow/`, and
`workflow/mod.rs` adds exactly two declarations — `pub mod pending_wake_up;` and `pub mod wake;` —
so merging it is what makes `pending_wake_up.rs` (1,244 lines) and `wake.rs` (614 lines) compile at
all. That was the first half of #220.

Counting callers of each `pub fn` in `wake.rs` across the branch tree, outside `wake.rs` itself,
gives the second half is not there yet:

| entry point | external callers |
| --- | --- |
| `arm_step_wait` | 2 (`executor.rs:205`) |
| `cancel_run_waits` | 2 (`executor.rs:144`) |
| `readable_event_record` | 0 |
| `schedule_event_wake_ups` | 0 |
| `resolve_answer_wake_up` | 0 |
| `resolve_wake_job` | 0 |
| `drain_workflow_wake_queue` | 0 |
| `run_workflow_wake_job_consumer` | 0 |
| `sweep_overdue_wake_ups` | 0 |

So a `WAIT_FOR_EVENT` step can arm and cancel a wait, and nothing consumes the wake queue: no
registration in the event consumers, no timer calling `sweep_overdue_wake_ups`, no answer path. A
wait that never fires is invisible to the API surface differ, which means this row cannot be closed
by measurement alone — it needs the consumer wired and then a two-sided capture of a run that
actually resumes. That seam belongs with #151/#166 (queue producers and per-consumer namespace),
not with the action-type census.

### Stale workflow-run recovery: the sweep universe and the reference contract (2026-12-03, branch `feature/wf-recovery-universe`, source commit `b882bf1e`)

Provenance: the branch merged at `bbe79488`, so `workflow/repository.rs:760-797` carries the
universe-derived bound on main (`rust/crates/server/src/workflow/repository.rs`, md5
`ad47959ba8e487b1c9e19e612426bc1f`) and the block below is main's copy, not a lane insert. The legs
recorded here are lane legs, not gate evidence: they ran with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0` against a lane-private target directory, and no canonical
`rust/tools/test-workspace.sh` leg has run on a tree containing this change — the batch P gate stopped at
its fmt leg on another lane's file, so the harness verdict for this tree is still outstanding. The nine
OPEN rows below are contract findings against the vendored upstream tree and stay open regardless.

What this slice changes, one file, test module only:
`rust/crates/server/src/workflow/repository.rs:760-797`.
`only_a_stale_open_run_is_offered_for_recovery` guarded its keyset walk with the literal
`assert!(pages < 1_000)` while the retained harness database held 2,193 rows matching the sweep's own
predicate (`"databaseSchema" IS NOT NULL AND "activationStatus"::text IN ('CREATED','ACTIVE')`;
2,197 when this branch's legs started). The ceiling is now derived from the universe the query reports
— `provisioned_workspace_ids(pool, None, i64::MAX)` at `:760`, `while pages <= universe` at `:772`,
`assert_eq!(pages, universe, ...)` at `:786`, `assert_eq!(walked, all_workspaces, ...)` at `:792` — and
both failure messages name the page count, the row count, the predicate text and `current_database()`.
The guard is tighter than the one it replaces: a walk that terminates early now fails too. No
assertion was deleted and no bound was relaxed. The rejected alternative is recorded so nobody retries
it: an upper **id** bound excludes nothing because workspace ids are `Uuid::new_v4()`
(`rust/crates/server/src/auth/workspace_membership.rs:96`), so a concurrent insert lands below any
captured maximum.

Reproduction of the non-vacuity proof: `bash rust/parity/core-workflows/flip-wf-recovery.sh` inserts one
character into the product predicate at `repository.rs:415` (`id > $2` to `id >= $2`), which stops the
cursor advancing, and restores byte-exact by `cmp`; the script exits `FLIP_NOT_APPLIED` rather than
reporting a false green. Markers `FLIP_RED_RC` / `ARM_RESTORED` /
`FLIP_GREEN_RC`, contract in `rust/parity/core-workflows/WF-RECOVERY-UNIVERSE-2026-12-03.md`.

Lane legs on this tree (`/tmp/wf-fix-legs.log`, one log per leg under `/tmp/wf-leg-*.log`), run after the
branch was rebased onto main `4996db01`: `FMT_RC=0`, `CLIPPY_RC=0`, `TEST_RC_used_1=0`, `TEST_RC_used_2=0`,
`TEST_RC_workflow_used=0` (269 tests), `TEST_RC_fresh_1=0`, `TEST_RC_fresh_2=0`, `TEST_RC_203wf=0`,
`TEST_RC_wf_fresh_1=0`, `TEST_RC_wf_fresh_2=0`, `FLIP_LEG=0` carrying `FLIP_RED_RC=101` then
`FLIP_GREEN_RC=0`. All of them run with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` against
`CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`, so they are **lane legs, not gate evidence** — the
artifact profile differs from the canonical gate build. The retained-database case passed twice at 2,197
and 2,198 provisioned rows, and the `workflow::` slice pushed that database to 2,246 in a single run, which
is the accumulation the fix now absorbs. The canonical `test-workspace.sh` leg for this branch belongs to
the batch P gate run.

Vacuity caveat for anyone re-running these legs: `seeded_workflow_workspace` bails with `?` on
`test_redis_url()` (`rust/crates/server/src/workflow/test_support.rs:33`), which returns `None` for an
unset **or blank** `TEST_REDIS_URL` unless `NUDGE_REQUIRE_REDIS_TESTS` is set
(`rust/crates/server/src/test_support.rs:4-18`). Without that env a filtered `workflow::` leg reports ok
for tests that never ran. The legs here set `NUDGE_REQUIRE_REDIS_TESTS=1` and stamp a
`MATCHED <marker>=<n>` line read from the log's own `running N tests`, so a 0-match leg is labelled
`VACUOUS` instead of passing.

OPEN rows, all measured against the upstream tree
(`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/modules/workflow/workflow-runner/workflow-run-queue/`),
none of them closable by a port-side run alone:

1. **The sweep is not partitioned and enumerates a different universe.** Reference runs a `*/10 * * * *`
   cron (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:29`) over `NUMBER_OF_PARTITIONS = 10`
   (`:32`), one partition per tick taken from a cached counter (`:67`, `:140-153`), and its workspace
   list is `activationStatus: ACTIVE` only, ordered by `id ASC` (`:59-65`, `:68-70`). The port sweeps
   **every** workspace with `activationStatus IN ('CREATED','ACTIVE')` every 60 s in pages of 500
   (`rust/crates/server/src/workflow/dispatcher.rs:50` interval, `:51` 500 workspaces per tick, `:49` 50
   runs per page, `:626-681` the walk, `:636` the listing call) — so it also sweeps
   not-yet-active tenants and its per-tick cost grows with the workspace count, which is exactly the
   accumulation this test guards.
2. **The port enqueues, the reference probes first.** The reference batches its partition
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:74-84`), then runs four existence probes per
   workspace (`checkAndEnqueue` `:106-138`, probes `:155-208`) and enqueues a job on `workflowQueue` only
   when at least one matches (`:125`). The port calls `reconcile_stale_runs` for every workspace on every
   tick with no existence check first (walk `rust/crates/server/src/workflow/dispatcher.rs:653-676`, call
   at `:661`).
3. **Two predicate branches are missing.** Reference: `"status"::text = 'NOT_STARTED' OR ("status" =
   'ENQUEUED' AND ("enqueuedAt" < $threshold OR "enqueuedAt" IS NULL))`
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:160`, mirrored in
   `utils/get-staled-runs-find-options.util.ts:11-29`). Port: `status = ENQUEUED AND "endedAt" IS NULL AND
   "enqueuedAt" < now() - make_interval(secs => $2)` (`rust/crates/server/src/workflow/repository.rs:387-394`)
   — no `NOT_STARTED` branch even though the constant exists (`workflow/runner/status.rs:6`), and the
   strict comparison drops rows with `enqueuedAt IS NULL`. A run in either of those states is never
   recovered. The upstream comments scope how much this matters: `NOT_STARTED` is kept for "old rows and
   dev seeding" and is compared as text because workspaces that ran the dropped 2.61 command lack the enum
   value (`utils/get-staled-runs-find-options.util.ts:9-10`) — so the missing branch is a legacy-row gap,
   not a live-state gap, and no capture proves either side's reachability.
4. **Threshold differs 30x.** `WORKFLOW_RUN_STALE_AFTER_SECONDS = 120`
   (`rust/crates/server/src/workflow/dispatcher.rs:48`) versus
   `STALED_RUNS_THRESHOLD_MS = 60 * 60 * 1000`
   (`constants/staled-runs-threshold.ts:1`). No capture exists of which one the reference's
   operator-visible behaviour depends on; needs a two-sided run before either side is called correct.
5. **The stuck classes are absent.** Reference separates `STUCK_RUNNING_RUNS_THRESHOLD_MS`
   (`constants/stuck-running-runs-threshold.ts:1`) and `STUCK_STOPPING_RUNS_THRESHOLD_MS`
   (`constants/stuck-stopping-runs-threshold.ts:1`), both also `60 * 60 * 1000`, probes four classes
   before enqueuing (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:107-119`, methods `:155-208`) and
   its worker runs three handlers (`jobs/workflow-handle-staled-runs.job.ts:22-32`): staled → re-enqueue,
   stuck-stopping → `status = STOPPED` (`workspace-services/workflow-handle-staled-runs.workspace-service.ts:141`),
   stuck-running → flagged in cache and re-checked on every sweep, with the outcome derived from the step
   states (`:155-254`, `:257-302`) and a false-positive log when the run self-recovers (`:198-200`).
   `grep -rni stuck rust/crates` returns 0 hits: the port has one class, ENQUEUED-too-long → re-enqueue
   (`reconcile_stale_runs` at `rust/crates/server/src/workflow/dispatcher.rs:539`, claim at `:573`).
6. **No retention job.** Reference has a `workflow-clean-workflow-runs` cron with
   `RUNS_TO_CLEAN_THRESHOLD_DAYS = 14` (`constants/runs-to-clean-threshold.ts:1`) and
   `NUMBER_OF_WORKFLOW_RUNS_TO_KEEP = 1000` (`constants/number-of-workflow-runs-to-keep.ts:1`), itself
   partitioned 10 ways (`cron/jobs/workflow-clean-workflow-runs.cron.job.ts:34`). The port's only
   counterpart is the UI lower-bound flag `isRunCountLowerBound` over `RUNS_TO_KEEP = 1000`
   (`rust/crates/server/src/workflow/core_list.rs:24`, `:1104`) — nothing deletes or archives runs.
7. **Residual of this slice's own fix.** `assert_eq!(pages, universe)` compares a listing at `:760` with a
   walk at `:772`, so a writer that provisions a workspace between the two makes the test red. Within the
   canonical harness that cannot happen (`--test-threads=1`, one process, `DB_TEST_LOCK`), but rows grew
   2,193 → 2,197 across this lane's own runs because several lanes share `nudge_cw_test_main`. A fully
   deterministic universe needs the sweep predicate scoped to a marker the fixture sets, which would
   change the SQL `dispatcher.rs:636` depends on — deliberately not done here.
8. **No in-flight dedupe.** Before touching anything, the reference reads the live queue
   (`messageQueueService.getInFlightJobs<RunWorkflowJobData>()` → `buildInFlightWorkflowRunIds`) and
   skips every staled run that still has an in-flight job
   (`workspace-services/workflow-handle-staled-runs.workspace-service.ts:69-74`, helper in
   `utils/build-in-flight-workflow-run-ids.util.ts`). `grep -rni -E 'in_flight|inflight' rust/crates/server/src/workflow`
   returns 0 hits, so a port run whose job is merely slow — not lost — is enqueued a second time. That
   is a duplicate-execution path, and it is invisible to the harness unless a test asserts on it.
9. **The claim is weaker than the reference's.** The reference claims each lost run with a conditional
   update that re-applies the full staled predicate plus the id batch
   (`...workspace-service.ts:95-105`, and its own comment at `:85`: "a run goes to the sweep whose
   conditional update claims it first"), setting both `status` and `enqueuedAt`. The port's claim is
   `UPDATE {table} SET "enqueuedAt" = now() WHERE id = $1 AND "endedAt" IS NULL`
   (`rust/crates/server/src/workflow/repository.rs:353-355`) — no status re-check, so two overlapping
   sweeps (or a sweep and a completing worker) can both claim the same run and enqueue it twice.

### Ledger state written during the batch L gate

Gate leg is still running when this is written: the script (pid 45697, `bash
rust/tools/test-workspace.sh`) is at `workflow::actions::live::live_step_db_tests`, 754 passed / 0
failed so far, and `HARNESS_RC` has not been appended yet — so main is not pushed on this turn's
wording, and the earlier "green" that reached the panel came from a lane-side log, not this one.

`.worktrees/events-queue` is gone and its 11 Gi build cache with it (49 Gi free on the volume after
the removal). The branch `feature/events-queue` at `f85cd99f` stays: 10 commits ahead of main, worktree
measured clean (`status --porcelain` empty) and no `.cargo-` locks on its target dir, which is the
condition for removing a worktree without losing anything. The other seven worktrees still carry
uncommitted paths — `app-billing` 10, `differ-fidelity` 11, `error-code-transport` 13,
`rest-app-routes` 5 (that one is the #215 module itself, deliberately uncommitted) — so none of them
is removable yet.


### Task #216 reference leg, measured on main@7b3a494c (2026-12-03 03:10Z)

Ran the five missing reference legs against `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`
with the tooling from `feature/app-behavior` (now on main at `a93e0d2b`). The leg
produced 7 artifacts under `rust/parity/app-behavior/reference/2026-12-03/`: one JSON
(150 KB, 5326 lines) and six PNGs (83-140 KB each). Two behaviors resolved cleanly
with five successful repetitions each:

- **side-panel**: present 5/5, settle 134-156ms (median 138ms, sd 7.65ms), removed
  257-330ms (median 277ms, sd 24.36ms), rectW 400px (constant).
- **add-column-dialog**: present 5/5, settle 239-278ms (median 268ms, sd 15.74ms),
  removed 135-163ms (median 156ms, sd 9.96ms), rectW 200px (constant).

Four behaviors did not resolve their selectors on the reference: `command-menu`
(CMD_SEL did not match after Cmd+K), `toast-inapp` (the more-options trigger did not
fire), `focus-cursor` (the Search button selector did not match), and `drag-column`
(the column header selector did not match). These are selector issues in the tool,
not parity divergences — the tool was written by the lane and needs adjustment for
the reference's actual DOM. The port side already has captures for all six behaviors,
so the two clean reference legs (side-panel, add-column-dialog) now have two-sided
data available for comparison.

**SUPERSEDED by the 07:15Z re-capture (see "Two-sided app-behavior captures, five scenarios" below).**
All four unresolved selectors now resolve on the reference: `toast-inapp` via the e-mail + Continue +
Forgot-password path on `/welcome`, `drag-column` via `[aria-roledescription="draggable"]`, `focus-cursor`
via the 15-hop Tab trail, `command-menu` after Cmd+K. Those rows were tool gaps, and closing them changed
the parity verdicts — this paragraph may no longer be quoted as "tool noise, nothing diverging".
Two further corrections from the same lane: the settle figures in the block above (134-156 ms,
239-278 ms) measure `present→stable`, while the new rows measure `first→last visual change`
(modal 174.8 ms, side panel 269-284.7 ms), so any row quoting a timing must name its metric; and the
reference origin is the one used here, `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` — the
`ws-17jjf9u2rgf2cjn2k3r5m7t8b` host that appears in lane briefs serves no workspace.

The standing rule is "never declare parity without two-sided capture". With 2 of 6
behaviors now having clean two-sided data, the count moves from 1 (command menu
smoke) to 2. The other 4 need selector fixes in `rust/parity/app-behavior/tools/capture.mjs`
before they can be compared. The tool is now on main, so the fixes can be made
directly without merging another branch.

## Batch L round-4 re-measure: 92 rows / 54 groups / 0 gaps, on `main@91d772b1` (2026-12-03 ~10:20 +0700)

### What ran, and against which code

```
python3 rust/tools/mint-port-token.py http://127.0.0.1:3040 /tmp/nudge-token-mine.json
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-creds.json
PORT_ORIGIN=http://127.0.0.1:3040 RUN_DATE=2026-12-03-batchL-round4 \
  python3 rust/tools/api-surface-diff.py        # DIFF_RC=0
```

Artifacts: `rust/parity/backend/api-surface-diff-2026-12-03-batchL-round4-{ledger.md,json}`, run log
`rust/parity/backend/batchL-round4-differ.log`, round-3-vs-round-4 comparison
`rust/parity/backend/batchL-round4-vs-round3.txt`. The generated block above is this run's output; this
section is the hand-written reading of it.

The port half was served by the `:3040` process (`pid 55946`, binary
`rust/target/debug/nudge-server`, mtime 09:20:53). Batch L's last `rust/crates` change is `bcee195c`
(09:42:33) and `git diff 4255a549..main -- rust/crates` is one file, `crates/server/src/skill/tests.rs`
(+3/−2) — a test file, so the wire surface the differ probed is `main`'s. The server was stopped with
`/bin/kill 55946` after the run and `lsof -i :3040 -sTCP:LISTEN` read empty.

Integrity: `errorBattery.writeGuard` recorded people `totalCount 1→1` on the reference and `1→1` on the
port, so the battery persisted nothing; 47 cases ran and every mutation case is argument-less.

### The number, and what moved in it

| family | round 3 | round 4 | delta |
| --- | --- | --- | --- |
| `rest` / `route-extra` | 37 | 37 | 0 |
| `rest` / `route-missing` | 15 | 15 | 0 |
| `rest-framing` / `framing` | 14 | 14 | 0 |
| `core/Query` + `core/Mutation` / `op-extra` | 6 | 6 | 0 |
| `port/metadata` / `introspection` | 1 | 1 | 0 |
| `metadata/dto` / `union-field-without-leaf-pin` | — | 2 | +2 |
| `metadata/dto` / `union-root-unreachable` | — | 1 | +1 |
| `metadata/error` / `error-*` (6 kinds) | — | 16 | +16 |
| **rows** | **73** | **92** | **+19** |
| **groups** | **46** | **54** | **+8** |
| measurement gaps | 0 | 0 | 0 |

Row-level: 0 of round 3's rows disappeared and 19 are new. Coverage is identical on both rounds —
`metadata` 477/477 ops, 569/569 args, 92/92 arg order, 3777/3777 DTO fields, 356/356 DTO types; `core`
534/534, 1296/1296, 268/268, 15226/15226, 534/534. The reference legs are the same shape as round 3
(`/metadata` 163/309/5 roots, core 116/418), so the reference did not drift either.

**Attribution that has to travel with the number: batch L's merges moved 0 previously-measured rows, and
the +19 is the instrument gaining legs.** `f049f3fc` merged the differ-fidelity union tooling
(`9e7660b7`, `ef2dcd36`) into `rust/tools/api-surface-diff.py`, and that is where all 19 rows come from:

- `UNION_PROBE_ROOTS` gained the `CommandMenuItemPayload` root `commandMenuItems`
  (`rust/tools/api-surface-diff.py:1075-1082`) — the round-3 tool (`c7340d88:rust/tools/api-surface-diff.py:937`)
  listed only the two page-layout unions. 8 rows.
- `metadata_union_cases()` gained the third condition, the bare `__typename` selection under the union
  (`rust/tools/api-surface-diff.py:3340-3356`), which is what raised the case count 44 → 47. 8 rows.
- the union DTO leg's defect classes were split into `union-unvalidated` / `union-absent` /
  `union-root-unreachable` / `union-field-without-leaf-pin`. 3 rows.

Name counts, same check as the one that caught the round-2 blind spot: in the round-3 tool
`union-name-condition` appears 0 times, `union-root-unreachable` 0, `union-field-without-leaf-pin` 0; on
`main` they appear 6, 5 and 4. So these rows were never invisible *and* unchanged — they are newly
measured, and they are real divergences, not regressions.

### The three clusters the new legs found, with their anchors

**Cluster 1 — `commandMenuItems` is not a validated root (9 rows).**
`UNION_REGISTRY` declares `CommandMenuItemPayload` with both members
(`rust/crates/server/src/metadata/api/selection.rs:2620-2630`), but the root itself has no `ROOT_FIELDS`
entry (`:4001`, the const declaration), so `is_validated_root` rejects it and the selection set under
`payload` is never compiled. Reproduced live on this tree rather than read off the ledger:

- port, `query{ commandMenuItems{ payload { ... on Nope { x } } } }` → `{"data":{"commandMenuItems":[]}}`
- reference, same query → `Unknown type "Nope". Did you mean "Role"?` with `code: GRAPHQL_VALIDATION_FAILED`
- port, `… on PathCommandMenuItemPayload { x }` → `{"data":{"commandMenuItems":[]}}`
- reference, same query → `Cannot query field "x" on type "PathCommandMenuItemPayload".`, `GRAPHQL_VALIDATION_FAILED`

That accounts for `error-code` ×2 (port `null` vs reference `GRAPHQL_VALIDATION_FAILED`, cited by the
instrument at `metadata/api/errors.rs:9`), `error-extensionKeys` ×2 (port `[]` vs `["code"]`),
`error-hasData` ×2 (port `true` vs `false`) and `error-message` ×2, plus the
`union-root-unreachable:CommandMenuItemPayload` row at `selection.rs:4001`. The existing behaviour is
pinned deliberately at `selection.rs:12722` — `assert!(!is_validated_root("commandMenuItems"))` inside
the validated-root test — so whoever fixes this moves the pin with the fix; the pin is not the bug.
Owner: no lane holds this region in the batch M list; `selection.rs` is union-configuration's and
meta-converge's shared file, so it needs an explicit owner before a lane touches it.

**Cluster 2 — the widget-not-found envelope (8 rows).**
`union-name-condition:PageLayoutWidgetPosition` and `union-name-condition:WidgetConfiguration` both run
`getPageLayoutWidget(id:"11111111-1111-1111-1111-111111111111")`, so what they measured is the missing-row
error, not union behaviour: reference `Page layout widget with ID "11111111-…" not found` with
`extensions: ["code","userFriendlyMessage"]`, `userFriendlyMessage: "An error occurred."`, no `subCode`;
port `Page layout widget not found` with `["code","subCode","userFriendlyMessage"]`,
`subCode: PAGE_LAYOUT_WIDGET_NOT_FOUND`, `userFriendlyMessage: "Page layout widget not found."`. The code
that chooses those values is `rust/crates/server/src/metadata/api/page_layouts.rs:216-221`
(`widget_not_found`), not the generic writer — the instrument's `portFileLine`
(`metadata/api/errors.rs:151`, `:67`) points at `to_json`/`with_user_friendly_message`, which is the same
first-quoted-string weakness already recorded for `portFileLine`. Do not route these 8 rows to the
error-code-transport lane on the strength of that cite: `feature/error-code-transport` shapes parser and
variable errors, and these rows are a page-layout resolver's own extension block.

**Cluster 3 — union-typed fields with no leaf pin (2 rows).**
`PageLayoutWidget` has 13 `OBJECT_FIELD_TYPES` triples (`selection.rs:3575-3592`) and none of them types
`position` or `configuration`, so a bare selection on either answers `errors: null` where the reference
rejects with `must have a selection of subfields`. Anchor as emitted: `selection.rs:2825` (the
`OBJECT_FIELD_TYPES` const). `feature/union-configuration@f0148ed1` adds
`("PageLayoutWidget", "configuration", "WidgetConfiguration!")` and the
`widget_configuration_typename` resolver, so it closes the `WidgetConfiguration` row only — checked
against its own diff, which carries no `position` triple. `union-leaf:PageLayoutWidgetPosition` stays
open after that merge.

### Carried families, unchanged, and their anchors

- 37 `route-extra`: every one is an `/auth/*` credential endpoint with no upstream controller —
  `auth/routes.rs:21-31` (`check-user`, `roles`, `sign-out`, `sign-up`, `token`, `tokens`, `api-keys`×3),
  `auth/account_tokens.rs:58-95` (7 rows), `auth/two_factor.rs:1845-1853` (9 rows),
  `auth/workspace_lifecycle.rs:1575-1579` (5 rows), `auth/sso.rs:135`. The reference answers
  `cannot route` for every method the port registers, which is behaviour, not a scan artifact.
- 15 `route-missing`: `/application-registration-claim/github/callback`, `/file`,
  `/rest/ai-front-components/drafts/{}` (+`/preview-error`), `/rest/ai/generate-text`,
  `/rest/front-component-shared-dependencies/{}` (+`{}/{}`), `/rest/front-components/{}` (+`{}/{}`),
  `/rest/open-api/core`, `/rest/open-api/metadata`, `/rest/sdk-client/metadata` (+`/{}`),
  `/rest/sdk-client/{}/{} (+`{}/{}/{}`). Router anchor `routes/mod.rs:32`, prefixes at `:30`.
- 14 `framing`: causes unchanged from round 3 — header-set 4, caching-header 3, method-dispatch 3,
  guard-order 2, empty-body-acceptance 2, over 51 credentialed comparisons on 17 paths. The
  method-dispatch half of it is the port's 405-vs-reference-404 pair (`POST /auth/apps/authorize`,
  `POST /healthz`, `GET /oauth/introspect`) and the port's 200-vs-reference-400 pair on
  `POST /graphql` / `POST /metadata`.
- 6 `op-extra` and 1 `introspection`: see the correction below — one of these six is not what its row
  says.

### Two ledger corrections this measurement produced

1. **`extra-op:search` is not confirmed port-only.** The row's reference half comes from reference core
   *introspection*, and a live probe contradicts it: `POST /graphql {"query":"query{ search }"}` against
   the reference answers `Field "search" of type "SearchResultConnection!" must have a selection of
   subfields`, i.e. graphql-js knows the field, while `fields(includeDeprecated: true)` on the same
   endpoint lists 116 Query fields and `search` is not among them. The port's core plane does publish it
   (540 root fields). So the measured divergence is *introspection visibility of a root the reference
   hides*, not an operation the port invented. The other five roots — `currentWorkspace`,
   `recordPermissions`, `createFileUpload`, `completeFileUpload`, `abortFileUpload` — were probed the
   same way and the reference answers `Cannot query field … on type "Query"/"Mutation"`, so those rows
   stand as port-only surface.
2. **The batch M candidate list was stale in four places**, measured with `git merge-base
   --is-ancestor` and `git rev-list --count main..<branch>`: `feature/app-behavior` (`6f2f1aeb`),
   `feature/skill-plane` (`c4923fd1`), `feature/cell-renderers` (`4508bd05`) and `feature/record-drag`
   (`0148ccba`) are all ancestors of `main` with 0 commits over it, and `feature/popover-anchor` has no
   local or `origin/` ref at all (it landed as `3f2c7e53`). `feature/app-billing` is a different case:
   it is *not* merged because `3c848de8` reverted `4f2f89d2`, and its `merge-tree` against `main` now
   conflicts modify/delete on all five `app_billing/` files.

### Task ledger for this round

- **#213** (re-baseline the ledger on a server built from the merged tree): this section and the block
  above are that re-baseline. The number that describes `main` today is 92 / 54 / 0.
- **#217** (the differ's union leg never parsed `UNION_REGISTRY`): the run is the proof — `union leg:
  CommandMenuItemPayload via UNION_REGISTRY (2/2 members), PageLayoutWidgetPosition via UNION_REGISTRY
  (3/3), WidgetConfiguration via UNION_REGISTRY (29/29)`, against `selection.rs:2620`/`:2632`/`:2646`,
  and the `unvalidated unions` cause text is gone from the block.
- **#218** (the port core leg could not see `coreWorkflows`): the run reads the hand-dispatched table —
  `handDispatched=6 unpublished=['coreWorkflows']` — from `CORE_ROOT_FIELDS`
  (`rust/crates/server/src/query/entry/graphql.rs:3573`, consumed at `:3584`). The family is now
  measurable; it still emits no row, which is the same finding the core-workflows lane recorded: the
  reference hides the whole family from introspection on both planes.
- **#219** (the expired-token case never reached the expiry branch): the port leg now mints its own
  expired token from the server env (`rust/tools/api-surface-diff.py:3298`, dispatched at `:3506-3511`),
  both envelopes agree, and `measurementGaps` is 0 — so the leg is no longer environmental.
- Opened by this measurement, no tracker id assigned here: cluster 1 (`commandMenuItems` root
  validation, 9 rows, `selection.rs:4001` + the pin at `:12722`), cluster 2 (widget-not-found envelope,
  8 rows, `page_layouts.rs:216-221`), cluster 3's residual half (the `position` triple,
  `selection.rs:3575-3592`), and the instrument gap behind correction 1 (absence must be probed live on
  the reference core plane before an `op-extra` row can be read as port-only).
- Still open from earlier rounds and untouched by this one: the 37 `/auth` route extras, the 15 route
  misses (owner `feature/rest-app-routes`), the 14 framing rows, `#215`, `#216` (4 of the 6 app-behavior
  reference legs still unrunnable), `#220` second half (the wake queue has no consumer),
  `#203`/`#196`/`#154`/`#160`/`#168` (meta-converge and core-workflows handoffs).

Batch M's merge order, per-lane owners and the predicted row movement are in
`rust/parity/RESUME-2026-12-03-M.md`.

## Batch M gate verdict (2026-12-03, tree `1441a87b`)

Canonical gate legs, each read from the rc marker written into its own log rather than from the wrapper's
exit status:

| leg | command | verdict |
|---|---|---|
| format | `cargo fmt --all --check` | `FMT_RC=0` (`/tmp/batchM-fmt.log`) |
| lint | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `CLIPPY_RC=0`, finished in 51.51 s (`/tmp/batchM-clippy.log`) |
| tests | `bash rust/tools/test-workspace.sh` | `HARNESS_RC=0` at `/tmp/batchM-gate.log:3211` — 3,133 `test … ok`, zero `test result: FAILED`, isolated DB `nudge_workspace_test_86082`, redis 6387, metadata redis `redis://127.0.0.1:6380/15` |

Merge composition (no source file in the batch came from a lane whose gate was never run — the
core-workflows slice landed as evidence only, `git diff --name-only` on its merge range carried 0 `.rs`):
`1412de5c` + `b5d73ba1` + `1441a87b` (the `#203` answer-core seam pinned on main's
`core_operation(&…, selected: &SelectedOperation, variables)` at
`rust/crates/server/src/query/entry/graphql.rs:3617`; non-vacuity proved by
`bash rust/parity/core-workflows/flip-203.sh` → `FLIP_RED_RC=101` / `ARM_RESTORED=1` / `FLIP_GREEN_RC=0`).
Two lane hunks were REJECTED because main already moved past them: the `query/entry/schema.rs` SDL
registration (it would publish `answerToolCall` into `schema_type_specs`, which the reference hides from
introspection on both planes) and a `core_operation(field, variables, is_query)` signature.

Ownership rulings recorded so the next batch cannot re-create the collision:

- `crates/server/src/workflow/**` LANDED through `feature/auth-flow-pages` in batch N (`450375f3`), and
  branch `feature/workflow-wake` (`301041dd`) must NEVER land. The ruling recorded at the batch M merge
  named `feature/workflow-wake` as the single landing path because
  `git diff feature/workflow-wake feature/auth-flow-pages -- rust/crates/server/src/workflow` measured
  EMPTY at that moment, with only `.worktrees/auth-flow-pages` holding newer uncommitted edits. That
  equality no longer holds: the auth-flow lane committed the compile-and-prove slice on its own branch
  (`3a53c302` makes the wake slice build, `29a89653` records that the build break was the branch's own),
  so `feature/auth-flow-pages` carries the buildable version and `feature/workflow-wake` carries the same
  files without those fixes. Measure content per path at merge time, not the branch chosen at planning
  time; a shared path with two owners is resolved by diffing the two branches on that path.
- `metadata/api/**` belongs to the meta-converge lane, which also carries the salvaged `#227` public-auth
  slice as `8618cab7` (from `feature/md-error-envelope@17c93cc7`). That slice has never been compiled:
  the visibility of `service::stub_root` / `stub_root_value` is unverified, so `#227` stays OPEN.
- `#233` (front-app command-menu read → `Application.commandMenuItems`, `records.rs:62` + `:251-256`) is a
  merge BLOCKER for `feature/md-error-envelope`, not a follow-up: the port's current request shape is
  rejected by the reference (`Unknown argument "paging" on field "Query.commandMenuItems"`) and the harness
  cannot see it because `metadata/api/test_support.rs:160` bypasses `validate()`.

Frontend state measured on this tree, so the stub-page count stops being quoted from a stale round:
`crates/front-app/src/app.rs` has 4 `StubPage` arms left — `:301` `/workspace-activation`, `:302`
`/create/profile`, `:316` `/getting-started`, `:321` `/chat/*rest`. `/chat/*rest` is the only one whose
upstream counterpart is a real surface (thread list, composer, agent-run stream over
`onAgentChatEvent`), so it is the next frontend dispatch. `feature/auth-flow-pages` replaces the
`/workspace-activation` and `/create/profile` era with `auth_pages/steps.rs` and its four onboarding
routes (`app.rs:308-311` on that branch); the branch's `-88` in `pages/utility.rs` is that relocation, and
its redirect is pinned by `steps.rs:1332-1347`, not by a deleted assertion.

Nothing in this section claims parity for an unmeasured row: `#227`, `#232`, `#233`, `#164`, `#230`,
`#235` (`/chat/*rest`) and the `#220`/`#222` wake wiring all remain OPEN pending two-sided captures.



### Batch M row movement, attributed (measured from the two JSON artifacts)

Source of every number here: `totals.byFamily` and the `ledger[]` group keys of
`rust/parity/backend/api-surface-diff-2026-12-03-batchL-round4.json` vs
`api-surface-diff-2026-12-03-batchM.json`.

Rows 92 → 78 (−14), all of it in three families:

| family | before | after | delta |
| --- | --- | --- | --- |
| `rest/rest-route-missing` | 15 | 4 | −11 |
| `rest-framing/framing` | 14 | 12 | −2 |
| `metadata/dto/union-field-without-leaf-pin` | 2 | 1 | −1 |

Unmoved, so they cannot be reported as touched: `rest/rest-route-extra` 37, the whole
`metadata/error` family 16 (error-message 4, error-extensionKeys 4, error-code 2, error-subCode 2,
error-userFriendlyMessage 2, error-hasData 2), `core/Query/root-op-extra` 3 +
`core/Mutation/root-op-extra` 3 (still #186/#214), and `port/metadata/introspection` 1.

Groups 54 → 56 **while rows fell** — the ledger is keyed per (family, kind, example), so the count
moved because three group keys appeared and one disappeared:

- `+ rest-route-missing / missing-route:/file`
- `+ error-extensionKeys / union-real-member-condition:CommandMenuItemPayload:metadata`
- `+ error-message / union-real-member-condition:CommandMenuItemPayload:metadata`
- `− rest-route-missing / missing-route:/application-registration-claim/github/callback`

The two `CommandMenuItemPayload` groups are NOT a regression introduced by batch M: the union
real-member-condition probe is the leg the differ-fidelity work added, so it *started seeing* an
error-envelope difference that was previously invisible. Net effect on the honest reading of this
run: 14 rows genuinely closed, 2 rows newly visible, 1 route-missing row re-pointed from a GitHub
OAuth callback path to `/file`. Quoting "78" upward must carry that sentence.

## Batch N auth-block capture audit (2026-12-03, tree `450375f3`) — UI parity OPEN

The auth/onboarding front-app block landed in batch N. `rust/parity/auth-flow/diff.json` holds 24 capture rows over 12 routes, each with `reference.json`/`port.json` and a `.png` pair per state.
Re-read as path pairs rather than bare node counts, most rows do not compare the same page on both sides:

| route | side | reference path | port nodes | ref nodes | anim |
|---|---|---|---|---|---|
| verify-email | authed | `/objects/probes` | 91 | 1584 | eq (mis-grab) |
| verify-email | guest | `/verify-email` | 91 | 1198 | eq |
| reset-password-token | authed | `/objects/probes` | 869 | 1593 | NE (mis-grab) |
| reset-password-token | guest | `/welcome` | 76 | 1271 | NE (mis-grab) |
| invite-hash | authed | `/objects/probes` | 76 | 1613 | eq (mis-grab) |
| invite-hash | guest | `/invite/2cd863e7-a152-442a-b94d-aec2930bc819` | 76 | 1237 | eq (mis-grab) |
| workspace-activation | authed | `/objects/probes` | 64 | 1600 | eq (mis-grab) |
| workspace-activation | guest | `/welcome` | 76 | 1237 | eq (mis-grab) |
| create/profile | authed | `/objects/probes` | 86 | 1580 | NE (mis-grab) |
| create/profile | guest | `/welcome` | 76 | 1239 | eq (mis-grab) |
| sync/emails | authed | `/objects/probes` | 126 | 1602 | eq (mis-grab) |
| sync/emails | guest | `/welcome` | 76 | 1239 | eq (mis-grab) |
| invite-team | authed | `/objects/probes` | 80 | 1602 | eq (mis-grab) |
| invite-team | guest | `/welcome` | 76 | 1239 | eq (mis-grab) |
| book-call | authed | `/objects/probes` | 68 | 1602 | eq (mis-grab) |
| book-call | guest | `/welcome` | 76 | 1239 | eq (mis-grab) |
| plan-required | authed | `/objects/probes` | 83 | 1318 | NE (mis-grab) |
| plan-required | guest | `/welcome` | 76 | 1239 | eq (mis-grab) |
| authorize | authed | `/authorize` | 51 | 1212 | eq |
| authorize | guest | `/welcome` | 76 | 1243 | eq (mis-grab) |
| getting-started | authed | `/objects/probes` | 203 | 1593 | eq (mis-grab) |
| getting-started | guest | `/welcome` | 75 | 1270 | eq (mis-grab) |
| dpa | authed | `/settings/legal/dpa` | 234 | 1635 | eq (mis-grab) |
| dpa | guest | `/welcome` | 75 | 1250 | eq (mis-grab) |

- **22 of 24 rows are mis-grabbed.** Every `authed` row answers on `/objects/probes` — the reference redirects an invalid-token route in a signed-in session to the app shell — and 10 `guest` rows answer on `/welcome`. A shell-versus-auth-page node delta is not a page comparison, so those rows carry no parity information about the auth pages themselves.
- Only two rows are like-for-like paths: `verify-email`/`guest` (1,198 reference nodes vs 91 port nodes) and `authorize`/`authed` (1,212 vs 51). Both still show a large structural delta that stays unattributed because the surrounding session state differs from the port fixture.
- `styled` is empty in all 24 rows: no computed-style pairs were recorded, so the duration/easing/colour requirement is unmeasured for this block even where `animations` matches.

**Open task — blocks any auth-page parity claim.** Re-capture both sides with session state controlled per pair: guest captures send no cookie or token on either side; authed captures use a freshly minted port token, and the reference must be asked in a state where it actually renders the auth page instead of redirecting. Add the computed-style leg. Evidence dir `rust/parity/auth-flow/`, generator `capture-auth-routes.mjs`, differ `diff-auth-routes.mjs`. Until then #227/#228 and the onboarding step screens stay OPEN: batch N is a code landing, not a parity verdict.


## Batch N app-behavior capture audit (2026-12-03, tree `1fcbfcce`) — UI parity OPEN

Audited the evidence behind task #216 (app behavior: modal, toast, side panel, command menu,
drag, cursor/focus). Files: `rust/parity/app-behavior/captures/port-light.json` and
`rust/parity/app-behavior/reference/2026-12-03/reference-2026-12-03.json` (branch
`feature/app-behavior-captures`, tip `0f1b9a78`), produced by
`rust/tools/capture-app-behavior-2.mjs`.

**No behavior row is a two-sided pair.** `presentCount` is the number of reps (5) in which the
target element was actually observed on that side:

| behavior | port presentCount | ref presentCount | port timing/geometry | ref timing/geometry | verdict |
| --- | --- | --- | --- | --- | --- |
| command-menu | 5 | 0 | settle 82-138ms, w400/h900 | none | one-sided (port only) |
| side-panel | 0 | 5 | none | settle 134-156ms, w400/h900 | one-sided (ref only) |
| add-column-dialog | 0 | 5 | none | settle 239-278ms, w200/h256 | one-sided (ref only) |
| toast-inapp | 0 | 0 | none | none | never triggered either side |
| focus-cursor | 0 | 0 | 5 samples | 5 samples | samples only, no open/close pair |
| drag-column | 0 | 0 | `drag: "no-header"` | headerCss + 1 ghost | port grid had no header |

Root cause for 3 of the 6 rows is a fixture asymmetry recorded in the artifacts themselves:
`meta.hasRecord` is `false` on the port side and `true` on the reference side
(`port-light.json` meta vs `reference-2026-12-03.json` meta). With no record row on
`http://127.0.0.1:3060/objects/people`, the port cannot open a side panel, and the column header
that drag targets is absent (`drag: "no-header"`), so those steps measured nothing on one side.

Root cause for the invalidity of the whole set is the same class as the auth-block defect above: the
tool records only the **requested** route in `meta.authedUrl` and never the **landed** url, so a
redirect or an empty grid is silently turned into a `presentCount: 0` on one side.
`grep -c '"url"' rust/parity/app-behavior/captures/port-light.json` = 0 and the same for the
reference file; `rust/parity/app-behavior-2/_recon/*.json` carry `meta`, `peopleRows`, `people`,
`welcome` keys and no url either.

### Open tasks

- #216 (app behavior parity) stays OPEN: re-capture with `hasRecord: true` on both sides — serve the
  port on a DB seeded by `rust/tools/seed-parity-fixture.py` — and require, in
  `rust/tools/capture-app-behavior-2.mjs`, that `meta.landedUrl` equals the requested route per
  behavior (write it next to `meta.authedUrl`, which the tool already sets) before a row counts.
  Each of the 6 behaviors must show non-zero `presentCount` on BOTH sides, plus the computed-style
  leg (`transition`/`animationName` already collected at capture-app-behavior-2.mjs:196, :291, :849,
  :1165) in the same rep, otherwise emit the row as UNPROVEN.
- The command-menu / side-panel / add-column-dialog timings that do exist are single-sided and may
  not be quoted as parity numbers in any report until the opposite side is captured.


## People-index DOM pair audit (2026-12-03, tree `9be12a93`) — evidence VALID, deltas partially UNLEDGERED

`rust/parity/people-index/diff-after.json` passes the capture-validity rule that failed the auth-flow
and app-behavior blocks: both sides name the same route (`/objects/people`), the pair set is 51 named
DOM nodes, each row carries a computed-style leg, and the census is real — **390 differences**
(309 style, 36 aria, 34 structure, 8 geometry, 2 text, 1 reference-missing). `diff-before.json`
(427) and `diff-main-vs-reference-2026-12-02.json` (427) are the same instrument on earlier trees.

`grep -c flexDirection rust/UI_PARITY.md` = 0 and `grep -c 'people-index/diff-after'` = 0, so the
layout-family rows below were never written up. Open tasks (all measured, none yet ledgered):

**`gridShell`** (5 rows)
  - `display` style: reference `flex` vs port `block`
  - `minWidth` style: reference `auto` vs port `1340px`
  - `flexDirection` style: reference `column` vs port `row`
  - `role` aria: reference `None` vs port `table`
  - `aria-label` aria: reference `None` vs port `Records`

**`headCellCheckbox`** (18 rows)
  - `display` style: reference `block` vs port `flex`
  - `position` style: reference `sticky` vs port `relative`
  - `zIndex` style: reference `14` vs port `auto`
  - `left` style: reference `12px` vs port `0px`
  - `minWidth` style: reference `28px` vs port `auto`
  - `alignItems` style: reference `normal` vs port `center`
  - `justifyContent` style: reference `normal` vs port `center`
  - `gap` style: reference `normal` vs port `4px`
  - `padding` style: reference `0px` vs port `1px 0px 0px`
  - (9 more rows on this node)

**`footerCellText`** (16 rows)
  - `y` geometry: reference `186` vs port `192`
  - `w` geometry: reference `209` vs port `183`
  - `h` geometry: reference `32` vs port `20`
  - `position` style: reference `relative` vs port `static`
  - `zIndex` style: reference `1` vs port `auto`
  - `top` style: reference `0px` vs port `auto`
  - `left` style: reference `0px` vs port `auto`
  - `width` style: reference `209px` vs port `183px`
  - `height` style: reference `32px` vs port `20px`
  - (7 more rows on this node)

**`headCellDrag`** (13 rows)
  - `position` style: reference `sticky` vs port `static`
  - `zIndex` style: reference `14` vs port `auto`
  - `left` style: reference `0px` vs port `auto`
  - `minWidth` style: reference `12px` vs port `auto`
  - `color` style: reference `color(display-p3 0.2 0.2 0.2)` vs port `color(display-p3 0.6 0.6 0.6)`
  - `borderBottomWidth` style: reference `1px` vs port `0px`
  - `borderBottomColor` style: reference `color(display-p3 1 1 1)` vs port `color(display-p3 0.6 0.6 0.6)`
  - `borderRightColor` style: reference `color(display-p3 0.2 0.2 0.2)` vs port `color(display-p3 0.6 0.6 0.6)`
  - `opacity` style: reference `1` vs port `0`
  - (4 more rows on this node)

**`footerCellField7`** (13 rows)
  - `display` style: reference `block` vs port `flex`
  - `position` style: reference `sticky` vs port `relative`
  - `zIndex` style: reference `8` vs port `auto`
  - `top` style: reference `auto` vs port `0px`
  - `left` style: reference `auto` vs port `0px`
  - `minWidth` style: reference `150px` vs port `0px`
  - `alignItems` style: reference `normal` vs port `center`
  - `gap` style: reference `normal` vs port `4px`
  - `fontWeight` style: reference `400` vs port `500`
  - (4 more rows on this node)

**Structure family (34 rows, first 8)**
  - `headCellDrag` tag: reference `div.header-cell.record-table-column-drag` vs port `span.cell-drag`
  - `headCellCheckbox` tag: reference `div.header-cell.record-table-column-chec` vs port `span.cell-checkbox`
  - `headCellField0` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`
  - `headCellField1` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`
  - `headCellField2` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`
  - `headCellField3` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`
  - `headCellField4` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`
  - `headCellField5` tag: reference `div.header-cell.record-table-column-fiel` vs port `span.record-header-cell`

The `gridShell` family is the highest-signal group: the port lays the grid shell out as
`display: block` + `flexDirection: row` + `minWidth: 1340px` where the reference is
`display: flex` + `flexDirection: column` + `minWidth: auto`, and the port puts
`role="table"` on the same node the reference leaves without a role. The `headPosition` pair shows the
reference header band is `position: sticky` while the port answers `position: relative` — the sticky
band is claimed CLOSED at `rust/UI_PARITY.md:3719` (item 5) and `:3313`, which contradicts this
capture; that row RE-OPENS unless the capture is from a tree before the fix landed (`capturedAt` in
the artifact is 2026-12-02, tree `da1faacb`-era), so the first step is a re-run on the current main.

### Open tasks
- Re-run `rust/tools/*people-index*` capture on the post-batch-N build, then re-attribute each of the
  390 rows: sticky/`flexDirection`/`role` rows that reproduce are product fixes, rows that vanish are
  historical. Until then the people-index section may not be quoted as parity evidence.
- Land the grid-shell layout delta (`display`/`flexDirection`/`minWidth`) and the `role="table"`
  aria delta as one lane task against the record-table shell; both are node-pair measured here.

## Batch N gate verdict (2026-12-03, tip 7c03b237)

Measured from the canonical gate log; each rc was echoed into the log by the leg itself. The fmt and
clippy legs ran on the batch N merge tree `450375f3`; the crates have not moved since, only parity
documents and the harness's own EXIT trap. The harness leg ran on `7c03b237`.

- `cargo fmt --all --check` -> `FMT_RC=0`
- `cargo clippy -j 2 --workspace --all-targets -- -D warnings` -> `CLIPPY_RC=0`
- `bash rust/tools/test-workspace.sh` -> `HARNESS_RC=0` (passed=3174 failed=0)
- `origin/main` after the fast-forward push: e603131e

Two earlier harness markers on this batch are NOT results and are recorded here so nobody reads them
as one: the first attempt was stopped by the supervising wrapper's wall-clock cap while it was still
compiling the test target (`Finished dev profile in 5m 08s` then no `test result:` line at all), and
the second attempt exited 1 in the database pre-flight because its wrapper exported a PATH without
`/usr/local/bin` and `/opt/homebrew/bin`. Both runs tested nothing.

Evidence blocks invalidated in this batch and therefore still OPEN: the app-auth DOM pair set
(22 of 24 pairs compare different pages and the computed-style leg is empty) and the app-behavior
set (0 of 6 behaviors have a two-sided pair; the port fixture has no record row and no landed URL is
captured). The app-behavior artifacts merged in this batch are pilot captures, not parity evidence.

## Batch O gate verdict (2026-12-03, tip 4996db01)

Four lanes merged into main off batch N `450375f3`, each merged at the tip measured when the
merge ran (not the tip planned):

- `73f7be06` feature/billing-divergences `2e4a1cec` — `app_billing/{charge,credits,mod,test_support}.rs`
- `f6b70383` feature/meta-converge-2 `2b0d5f47` — `metadata/api/{handlers,page_layout_position,selection,service,views}.rs`
- `a4857555` feature/deprecation-leg `d0b0cacc` — differ/tools + parity docs, no Rust
- `758ed690` feature/app-behavior-captures `3fc620f7` — captures + parity docs, no Rust

Gate legs on this tree: `FMT_RC=0` and `CLIPPY_RC=0` measured by /tmp/batchO5.log, `HARNESS_RC=0`
with passed=3191 failed=0 measured by /tmp/batchO6.log. Batch N's own harness leg was green separately
(passed=3174 failed=0 on tree `7c03b237`).

Two fixes were needed after the merges, both on main, both attributable to a lane that never
compiled its own test target:

- `88e9809d` — `crates/server/src/app_billing/credits.rs` used `LimitSpec` at :762/:811/:840 with no
  import (3x E0422 in the `db_tests` module). The billing lane ran `cargo check` on the LIB only.
- `4996db01` — rustfmt collapse of the `viewFields` assertion the meta-converge merge reflowed.

Invalidated markers, do not read these as verdicts: `/tmp/batchO4.log` holds `FMT_RC=1` and
`CLIPPY_RC=101` from the pre-fix tree `758ed690`, plus an earlier `HARNESS_RC=1` written by a
pre-flight PATH failure. `/tmp/batchO5.log` holds `HARNESS_RC=skipped_disk` — an environment
event, not a test result.

`/tmp/billing-ledger.patch` was NOT applied: `git apply --reverse --check` returns rc=0, so all 29
rows it adds are already on disk. The chain's `BILLING_PATCH_REJECTED` line was a false alarm.

## Two-sided app-behavior captures, five scenarios (2026-12-03 ~07:15Z, branch `feature/app-behavior-captures`, artifacts on main via `758ed690`)

Supersedes the batch N audit above and the invalidated batch O artifact set. Tool: `rust/tools/capture-app-behavior-2.mjs`
(88,841 B on main). Matrix: 5 scenarios x 2 themes x 2 sides, reps=2, all legs rc=0, every leg `found=2/2`.
Artifacts: `rust/parity/app-behavior-2/{modal,toast,side-panel,drag,focus}/{port,ref}-*.json` plus `*-compare.json`
and the lane record `rust/parity/app-behavior-2/LANE-216-2026-12-03.md`. Reference legs are read-only: 22 read ops, 3 auth
ops, 4 telemetry, 0 writes, column order unchanged (`_readonly-audit.txt`, `_audit_reference_readonly.py`).

1. **modal / add-column popover** — two-sided (light+dark). Frame agrees exactly: 200x256 @ x=1232 both sides
   (`record-table.css:463-471`; ref y=120 vs port y=127, a 7 px drop). Port root is `position: fixed` with
   `z-index: 2147483647` + inline inset, reference root is `position: static; z-index: auto` inside its positioner — a
   mechanism difference, not a geometry one. Port option labels are all exactly 143 px wide where the reference
   shrink-wraps 28-143 px (`record-table.css:554-560`); ref `max-height: 775px` / `overflow: auto` vs port
   `max-height: none` / `overflow: visible`, with the pixel probe showing neither side paints outside the frame
   (`_pixel-probe-modal-{light,dark}.txt`). `opacity 0.15s ease-out` identical; enter/exit within 12-16 ms.
2. **toast** — two-sided (light+dark), strongest agreement: 19=19 nodes, rect 296x54 @ (1132,834) identical to 0 px,
   identical tag histogram, identical style-event sequence including the same `_toastCountdown_1vuo8_1` keyframes
   (`animations.css:54`, `style.css:163`). Enter Δ1.3-2.5 ms (port later), exit Δ7.7 ms dark / 22.4 ms light (ref later).
   Deltas: port z-index 2147483647 (`style.css:157` + `tokens-{light,dark}.css:74`) vs reference 10002; port toast root
   carries `tabindex="-1"` (`toast.rs:142-145`), reference does not.
3. **side-panel** — two-sided (light+dark). Settled frame agrees exactly: 400x900 @ (1040,0) both sides
   (`front-app/src/side_panel.rs:9`, `:632-639`); root transition `width 0.3s ease` identical (`style.css:597`).
   Deltas: port subtree 266 nodes vs reference 60; port enter/exit 4-40 ms later; the reference plays
   `animatedContainerFadeIn` and `_skeletonShimmer_17v1i_1` during open and the port plays neither. This row supersedes
   any earlier row quoting -17 px / -79 px or an un-settled 134-156 ms reference settle.
4. **drag** — two-sided (light+dark). Ghost geometry agrees exactly at the final sampled position: 150x33 @ (483,88),
   z-index 2147483647, opacity 0.6 both sides. Mechanism differs and is the divergence: the reference (dnd-kit)
   restyles the header cell in place plus an overlay `div.s5e6ds0`; the port inserts a dedicated
   `div.record-column-drag-clone` (`record-table.css:362-369`, created `front-app/src/record_index.rs:1068`, handle attr
   `aria-roledescription="draggable"` at `:1316`). Ghost first observable 20/17 ms (ref) vs 14/15 ms (port).
5. **focus** — two-sided (light+dark). Equal-length 15-hop trails with 7-8 structurally diverging hops (logo anchor vs
   div; drawer link vs popover trigger; modal hops 10-13; panel hops 14-15). Port modal-open focus target is
   theme-dependent (input in light, popover trigger in dark). A11y contract deltas: port exposes role=grid rows/cells
   4/12 where the reference exposes none; tabbable 44 vs 26 and tabbable-minus-1 3 vs 55; dragHandles 8 vs 7; the
   reference maintains a roving set inside the add-column popover (zero=1, minus1=16) and the port maintains none
   (`front-app/src/layout.rs:408` is the shell roving setter, not the popover); focus ring at trail stop 2 is
   2 px solid vs 1 px auto.

### Ceilings on this evidence, stated as measured

- The port modal placement declarations (`position: fixed`, `z-index: 2147483647`, the four `[data-placement^=...]` rules)
  exist only in the stylesheet the running server serves, not in any of the 215 local refs; the binary build dir
  `/tmp/nudge-target-envelope` is gone, so attribution stops at `_served-css.txt` / `_served-vs-worktree-css.diff`.
  record-table.css, animations.css and both token files are byte-identical to what is served, so the other four rows keep
  worktree line numbers.
- The ms columns are upper bounds: a second driver (`feature/app-behavior-recapture`, pids 37872/57456) ran reps=5 legs
  against the same containers during this matrix (`_concurrent-driver.txt`). Geometry and node counts are settle-gated.
- Reference class-level style attribution is impossible by design (hashed class names); pairing is by visible text.
- **Still OPEN for #216**: main's tool records `meta.origin` and a single `url: location.href` (`:434`) but no per-rep
  landed URL, so a rep that silently measured a redirected page is still not rejected by the instrument. That guard exists
  only on `feature/app-behavior-recapture` (`landedUrl`, `landedRoute`, `landedUrlAfterClose`, and an `offRoute` reject list),
  which is #244's deliverable. Until it lands these five rows are two-sided but not route-proved.

### Tool ownership decision (coordination)

Two lanes carried divergent copies of the same paths: main / `feature/app-behavior-captures` at 88,841 + 30,462 B, and
`feature/app-behavior-recapture` at 86,748 + 26,193 B. `git merge-tree --write-tree main feature/app-behavior-recapture`
answers rc=1 with add/add conflicts on both tools and on `rust/parity/app-behavior-2/_recon/*.json`. Decision: the
captures lane is done (its artifacts are on main) and the recapture lane owns `rust/tools/capture-app-behavior-2*.mjs`
going forward; its landing path is main's file as the base with only the landed-url/route-shape increments re-applied, not
a wholesale overwrite of the 88 KB version, then a re-run of its own captures on the merged instrument.
# rest-route-missing rows and the REST auth census (2026-12-03, branch `feature/rest-routes`, tip `23ce7aaf`, NOT YET ON MAIN) — the `rest-route-missing` group (batch M count: 4)

Ledger group as committed: `rust/parity/backend/api-surface-diff-2026-12-03-batchM-ledger.md:33`
(`| rest | route-missing | rest-route-missing | reference declares /file … | 4 |`). The differ writes a
per-row JSON next to that file, but `api-surface-diff-2026-12-03-batchM.json` is not in any ref on this
repo (`git log --all --diff-filter=A -- <path>` returns nothing), so the table below is the row detail for
these four paths and the md line is the ledger citation. `MEASUREMENTS.md` carries the request/response
pairs; `probes/segment-order-2026-12-03.json` carries the dispatcher-ordering corroboration.

Status vocabulary, applied strictly: `CLOSED` only after a post-change capture from a build of this branch
shows the authed leg answering the reference's status and top-level keys. `RESIDUAL` means the port will
stay different by design or the difference belongs to another plane. `HAND-OFF` means the fix lives in a
file this lane may not edit.

| path | disposition now | what the branch changes | condition to close |
| --- | --- | --- | --- |
| `/file` | RESIDUAL (intentional, permanent) | nothing — no handler added | never; the reference's own `@Controller('file')` base has no handler and both sides answer the identical 67-byte `Cannot GET /file` 404. Belongs to #253 (differ must not harvest handler-less base paths) |
| `/rest/ai/generate-text` | HAND-OFF + RESIDUAL | nothing in `query/entry/**` | closes when #251 lands the reference's validation order (arity → trailing UUIDv4 → object name) in `rust/crates/server/src/query/entry/rest.rs`. The upstream surface is `POST`-only, so no `GET` handler belongs here |
| `/rest/open-api/core` | IMPLEMENTED, PENDING RE-MEASURE | alias registered at `rust/crates/server/src/routes/rest_app/mod.rs:57`, handler `open_api.rs::core_route` | authed `GET /rest/open-api/core` on a build of this branch returns 200 `application/json; charset=utf-8` with top-level keys `openapi, info, servers, components, security, externalDocs, paths`; unauthed returns the 403 `statusCode, messages, error` refusal |
| `/rest/open-api/metadata` | IMPLEMENTED, PENDING RE-MEASURE | alias registered at `rust/crates/server/src/routes/rest_app/mod.rs:58`, handler `open_api.rs::metadata_route` | same two legs on `/rest/open-api/metadata` |

### What the alias work does *not* claim

The reference's authenticated OpenAPI legs are 894,909 B (`core`) and 76,935 B (`metadata`); the port will
serve its ~5 KB document on the alias. That size gap is the pre-existing `/open-api/core` divergence and it
follows authentication, not path — see the correction section in `MEASUREMENTS.md`. The two alias rows close
on *routing* only: before the change the authed alias leg fell through to the record dispatcher (400
`object 'open-api' not found. eg: companies`); after it, the alias answers the discovery document the public
path answers. Closing the size gap means emitting a Nest-scale document from
`routes/discovery/open_api.rs::base_schema`, which is a different slice.

### Reference-side corroboration captured 2026-12-03 (live, read-only)

| leg | result |
| --- | --- |
| authed `GET /rest/open-api/core` | 200, 894,909 B (declared `Content-Length` 894,909), `application/json; charset=utf-8`, `openapi` 3.1.1, keys `openapi, info, servers, components, security, externalDocs, paths, webhooks, tags` |
| authed `GET /open-api/core` | 200, same 894,909 B, same keys, **different sha256 prefix** (`5fb9694d…` vs `9dbadbfb…`) — one document size, not one stable byte stream, so the alias/core pair can only be compared on length and key set |
| authed `GET /rest/open-api/metadata` vs `/open-api/metadata` | both 200, 76,935 B, and the **same sha256 prefix `e0c25db2f2d55fd5`** — the metadata alias is provably the same handler as the public path |
| unauth `GET /rest/open-api/{core,metadata}` | 403, 92 B, chunked (no `Content-Length`), bare `application/json`, keys `statusCode, messages, error`, both aliases sha `c7d104c0a77c9bb8` |
| people/companies `totalCount` around the battery | 1 → 1 and 2 → 2, so nothing persisted |

## Batch P gate verdict (2026-12-03, tip 89fd74fe)

Nine lanes merged onto post-batch-O main (`f20855b1` + the `61a9e22d` ledger splice + `352d6a79`), each at
the tip the merge actually applied:

- `e9e23af1` feature/instr-anchors `4bc85f81` — differ error anchors + the re-derived expired-token probe, `rust/tools/api-surface-diff.py` +211, no Rust
- `c45d745c` feature/wf-mount `ae46d675` — the WAIT-contract captures, no Rust
- `4b7238b0` feature/cmd-menu-callers `d016f094` — the argless `/metadata` document + `CommandMenuItemFields` fragment
- `02df9bb4` feature/rest-routes `14096433` — `/rest/open-api/{core,metadata}` aliases, the 41-row cluster census
- `d00a3326` feature/wf-boot `865a1cef` — the worker entrypoint, Dockerfile + prod compose
- `1f2243e0` feature/auth-capture `6a61cf50` — the #243 re-capture set
- `0b094ffe` feature/meta-converge-2 `4d11cd2c` — the post-batch-O stub-responder half
- `bbe79488` feature/wf-recovery-universe `93227a10` — the universe-derived sweep bound replacing `pages < 1_000`; merged with `-X ours` and `rust/UI_PARITY.md` restored to main's copy so the same block is not spliced twice
- `bd128537` feature/emailing-capture `0c0fd5b3` — #164 on the corrected premise (ClickHouse `messageView`/`shortLinkClick`, mirrored), migration `20260101000700_core_campaign_engagement.sql`, tip includes `0c0fd5b3`, which deletes the rows its db_tests write

Excluded from this batch, with the reason measured rather than assumed: `feature/md-error-envelope` is held
by #246 until #233's caller regression is visible to the harness (`test_support.rs:160` bypasses
`selection::validate`); `feature/workflow-wake` has an empty `git diff main HEAD -- workflow/` because
batch N `450375f3` landed the identical block; `feature/app-behavior-recapture` answers `merge-tree` rc=1
with four add/add conflicts on the capture tools — the landed-URL guard is being re-applied onto main's
88 KB tool as an increment, not as an overwrite.

Ledger work in this batch: `61a9e22d` spliced the three deferred row sets (the nine stale-run recovery
contract rows, the five two-sided app-behavior scenarios, the `rest-route-missing` dispositions) and
annotated the superseded "selector issues in the tool" paragraph instead of deleting it.

Gate legs on this tree: `FMT_RC` and `CLIPPY_RC` from `/tmp/batchP-gate.log`, harness passed=3239 failed= with
`HARNESS_RC=0`. Batch O's own leg was green separately (passed=3191 failed=0 on tree `4996db01`).

## Batch Q gate verdict (2026-12-03, tip 9ff62b12)

Legs merged, each measured before the merge (per-lane // counts and the post-merge
 guard are in the gate log): `feature/app-behavior-captures` (the #216 route-proof audit plus the
served-CSS provenance attribution), `feature/core-workflows` (the `schema.rs` registration handoff it
declined to land), `feature/emailing-capture` (the #164 unsubscribe/engagement cluster restated as a
source-derived evidence ceiling), `feature/rest-routes` (39 parity artifacts for #250-#254; its only
`rust/crates` hunk is the `open_api.rs` url-literal wrap that main already carries as `89fd74fe`, so the
merge is net-zero on code), and `feature/wf-recovery-universe` (retires the "not on main yet" provenance at
the stale-run recovery block; main's `workflow/repository.rs` md5 was verified equal to the branch's
assertion before merging).

Excluded with measurements, not judgement: `feature/chat-surface` (its tip grew from 0 to 5 `rust/crates`
files — `pages/chat.rs`, `chat.css`, `app.rs`, `pages.rs`, `index.html` — on a merge-base `e7f18a6f` that is
110 commits behind main, and two of those are shared registration files, so it needs its owner to rebase
onto `eb1ae633` and run its own legs before a batch can gate it), `feature/workflow-wake`
(`git diff main <lane> -- rust/crates` = 397 insertions / 7,584 deletions across 23 files, so the branch is
strictly behind main and a merge is a revert machine) and `feature/md-error-envelope` (12 commits, 4 files
under `metadata/api/**`, whose exclusive owner is the live meta-converge session; #233 is withdrawn —
upstream has no core-plane `commandMenuItems` — and the remaining blocker is a fixture that actually reaches
`selection::validate`, since `metadata/api/test_support.rs:160` never calls it).

Correction (2026-12-03 ~08:35Z, `e633adb9`): that last blocker was resolved after this verdict was written. The
parked branch now carries the fixture and the validated-root flip (`d8af725c`, pushed, fmt 0 / selection 83-0 /
`metadata::api` 333-0 / clippy 0, with three named red proofs including `BYPASS_RC=101`), so `feature/md-error-envelope`
is no longer held by a missing fixture. It is held because its H2/H5 copies are now WORSE than
`feature/meta-converge-2`'s — it keeps the UUID parse, keys the partial-data arm on a literal root-name list and
echoes the message it was fixing — so only its command-menu rows (`getRoles` bypass, the location-less envelope
for #249, the H6.1 arity entry) are still unique. See the `feature/meta-converge-2` block below.

Gate legs on this tree: `cargo fmt --all --check` rc=0, `cargo clippy -j 2 --workspace
--all-targets -- -D warnings` rc=0, `bash rust/tools/test-workspace.sh` rc=0 with passed=3239 failed=0 across 11 `test result:` blocks (recomputed from the harness log; the chain's
awk printed an empty failed field because the sum of zero matches renders blank).
Net code applied by this batch versus its start tip `eb1ae633`: 0 `rust/crates` files (none). The chain
logged this as `net_crates_vs_6f0e20b7 count=0` because the re-arm ran after the merges, so its `$PREV` was
the already-merged tip; the hand measurement against `eb1ae633` is also 0, which is the number that matters.
Differ re-measure rc=deferred: differ deferred to a hand leg with OUT_DIR/UI_PARITY_MD pointing at /tmp against the corrected 103-row baseline (the earlier
78/56 figure came from the pre-fix instrument).

## `feature/meta-converge-2` (`bff1124b` + `b4f8a23e`) answers the parked H2/H5 rows — branch state, NOT landed (2026-12-03 ~08:2xZ)

The lane was tasked with the `selection::validate` fixture that #246 was waiting on; instead it took
the H2/H5 handoff from `feature/md-error-envelope` and closed both on its own two-sided captures.
Verified against main before recording any of it:

- **H2 (not-found envelope on the page-layout roots)** — GraphQL `cases=17 matched=4 -> matched=15`,
  REST `paths=6 matched=3 -> matched=6`, bodies byte-identical including `"code":"PAGE_LAYOUT_NOT_FOUND"`
  on the REST plane. Sub-question (a) — why `getPageLayout` returns `data` while the tab root returns
  `data: null` — is answered by capture, not inference: the reference keys partial data by the **alias**,
  and the port's deciding site is `metadata/api/handlers.rs:284` with `ResponsePayload::errors`
  (`handlers.rs:97`); nullability itself already lives in `ROOT_TYPE_TEXTS` (`selection.rs:4577`, 33/361
  roots nullable), so the branch derives the partial-data arm from that table rather than a second list.
- **H5 (`PageLayoutWidget.position` union leaf)** — triple added at `selection.rs:3034`; the differ's
  union leg reports 3/3 members and 0 fields without a leaf pin, and the `union-unvalidated` row that
  named it disappears.
- **H3 stays open on purpose** (`INVALID_*` envelopes carrying a `subCode` the reference never sends,
  pin at `page_layouts.rs:1572`): reaching those writers needs a create/update on the reference, which is
  read-only. Not edited, so the row cannot close by accident.
- **Write-root not-found messages** are pinned by source-equality against the upstream flat-entity utils,
  not by a two-sided capture — a mutation would be needed. Still open.
- **NEW open row:** the metadata plane rejects multi-root documents. `layout-beside-good` and
  `tab-beside-good` are the only two cases still `DIFF`, and for a reason unrelated to H2 —
  `metadata/api/graphql.rs:383` raises `Operation "query" has more than one root field.` where the
  reference executes both roots and propagates nulls across them. This blocks the sibling-data half of
  H2(a) on the port side and sits on the same seam as #136. Owner: whoever takes root-count validation in
  that file.

**Ordering constraint for the differ (H1, #232).** The branch's `--differ-fidelity-selftest` exits 1 with
one new failure (`message of a constructed error cites the shared envelope writer instead of the line that
wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:170'`), and the cause is checked, not
taken on faith: `rust/tools/api-surface-diff.py:2651-2659` anchors on `subCode:
"PAGE_LAYOUT_WIDGET_NOT_FOUND"` and the literal `"Page layout widget not found"`, which main does write
(`metadata/api/page_layouts.rs:217`), while the branch replaced both with the reference's wording. The
replacement literal the handoff proposes (`"Page layout to update not found"`, `page_layouts.rs:259`)
**does not exist on main at all** — `grep` for `layout_to_update_not_found` over main's `page_layouts.rs`
returns nothing. So the fixture edit must land in the same batch as the merge, never before it: applied to
main alone it turns a green selftest red. Line numbers in the handoff (`:2358-2367`) are from the lane's
own copy of the tool; main's block is `:2651-2659`.

**Not comparable numbers, stated so they are not reused:** the lane's differ run reads
`rows=66 apiDivergences=66 dataDerived=0 gaps=0` against its own `:3051` binary. The corrected baseline on
main is 103 rows / 59 groups. The two figures are not a 37-row improvement — the fidelity selftest fails
on that tree, so some legs are not running under the same conditions. The re-measure (#257) and the batch
that merges this branch are one step, not two.

Merge-relevant facts: 5 files under `metadata/api/**`, +409/-52 (`errors.rs` +14, `handlers.rs` +7,
`page_layouts.rs` 326 changed, `selection.rs` +44, `service.rs` +70). `feature/md-error-envelope`
(`d8af725c`, 14 commits ahead) is **superseded for H2/H5** — the lane's copy removes the UUID parse so a
non-UUID `id` behaves like the reference's opaque string, keys the partial-data arm on `ROOT_TYPE_TEXTS`
instead of a literal root-name list, and uses upstream's `to update`/`to destroy` messages; landing both
copies would revert those three behaviours. What the parked branch still carries alone is the
`commandMenuItems` caller work behind #233.

## Retained-DB invariant: sibling suites grow `core."workspace"`, so a "flat universe" claim is scoped to one module (2026-12-03, measured by the emailing lane on the post-batch-P rebase)

The emailing lane re-ran its twice-run determinism leg on the rebased tip and the universe was flat for
its own module but not for the whole filtered run:

| leg | filter | universe before | after |
| --- | --- | --- | --- |
| 1 | `routes::rest_clusters::emailing` only | `mv=25\|slc=15\|topic=42\|ws=88` | identical |
| 2 | `routes::rest_clusters workspace_migrations standard_objects` | `ws=88` | `ws=104` |

The +16 rows are not the emailing writer. `query/runner/test_support.rs:235-243` — `drop_workspace` —
issues only `DROP SCHEMA "<name>" CASCADE`; it never deletes the `core."workspace"` row that seeding
created. So on a **retained** harness database (`nudge_workspace_test_<pid>`, kept by default here), every
suite that seeds-and-drops a workspace leaves the core row behind, and any assertion of the form "the
universe is unchanged across the run" is only true for the module under test.

Consequences to carry into other lanes:
- A before/after row-count check must be taken around **one** module's filter, or must name which tables it
  expects to move. Claiming global flatness from a single-module measurement is an overstatement.
- Any test that derives a bound from the workspace population (the stale-run recovery bound on
  `feature/wf-recovery-universe`, `workflow/repository.rs`) reads a number that grows with how many
  sibling suites ran earlier on that DB. A bound that happens to hold on a fresh DB and a bound derived from
  the measured universe are different claims — the second is the one that survives a retained DB.
- The batch Q/P harness legs report `passed=3239 failed=0` on their own retained DBs; those numbers are
  reproducible on a fresh DB, but a per-test row assertion inside them is not necessarily.

## The landed-URL guard is merged but its first certified run rejected all four legs — three distinct causes, only one is a port finding (2026-12-03, tool `3432d47d`, log `/tmp/recap-master.log`)

The recapture lane did the merge the increment-only way, and that is measured, not taken on faith: main's
instrument is 88,841 bytes and the branch's is 97,878, so main's selectors (the toast e-mail + Continue +
Forgot-password trigger, the `[aria-roledescription="draggable"]` handle, the 15-hop Tab trail) survived;
`landedUrl` appears 0 times on main and 11 times on the branch; 0 `rust/crates` paths on the branch; the
pre-rebase ref `2fb28ead` is kept. The lane also dropped its own `tagDelta`/synthetic-`DragEvent` transports
as dead code rather than merging them, which is the right call given main's `snapPre` + tiered `tagNew`
already sees in-place restyles.

Then the matrix ran with the guard enforcing: `end 08:04:19 tool=3432d47d` after `leg port/light rc=1`,
`ref/light rc=1`, `port/dark rc=1`, `ref/dark rc=1`. Reading the leg bodies rather than the rc:

| cause | what the log says | whose problem |
| --- | --- | --- |
| **candidate port divergence** | port `side-panel found=5/5 … landed=["/objects/people/:id" ×5]` while the reference's same scenario reports `routeOk=yes` on `/objects/people` — i.e. the port changes the route to the record page where the reference keeps the index route and renders the panel in place (`nodes` 124 vs 60) | **port-side, OPEN.** Do NOT record it as a defect yet: the two sides may have been driven with different side-panel state. Settle it by reading the reference's side-panel setting for that workspace and re-running with both sides in the same mode; only then is it a divergence or a match. |
| reference command-menu is still unmeasured | `command-menu found=0/5 landed=[null ×5]` with `errors=["0:\"[object Object]\" is not valid JSON" …]` on all five reps | **instrument-side.** The trigger's eval result is an object being fed to `JSON.parse`. So #216's missing command-menu pair has a named cause now — it is not the reference refusing, it is the tool. |
| reference modal lost a rep | `modal found=4/5`, rep 4 died in `walk()` at `<anonymous>:95:20` with `Cannot read properties of null (reading 'getBoundingClientRect')` | **instrument-side** — the DOM serializer is not null-safe; a partially-resolved overlay costs a rep. |
| focus scenario measures nothing | `focus found=5/5` but `enter=null exit=null nodes=null sampleMs=null` on BOTH sides | **instrument-side** — the focus legs have no timing path at all, so the keyboard-trail parity claim cannot come from this tool as written. |

Consequence to carry: a guard that rejects a *correct* reference navigation is worse than no guard, because
it discards the whole leg's artifacts. The per-scenario expectation must be a set of legal routes (opening a
record into `/objects/people/:id` is legal for side-panel), not the single requested route. Until that is
fixed, **none of the six scenarios is route-certified**, and the five two-sided scenarios landed earlier via
`758ed690` keep their "two-sided but not route-proved" wording.

## People-index DOM pair re-capture (2026-12-03, branch `feature/people-index-recapture2`)

### What the 390-row artifact was

Re-measured from the retained files: `rust/parity/people-index/diff-after.json` holds 390 rows over 51
keys, byKind `{style:309, aria:36, structure:34, geometry:8, text:2, reference-missing:1}`, and the
three families named in the audit count out at `gridShell` 5, `role`/aria 36, `headPosition` 1,
`headCell*` 91. `diff-before.json` in the same directory measures 427 rows over 54 keys. Neither file
carries a `capturedAt` key (their top-level keys are `reference`, `nudge`, `bodyBackground`,
`differenceCount`, `byKind`, `differences`), so the build they came from is a git fact rather than an
artifact field: `eaebf417` wrote them on 2026-12-02, against the `da1faacb`-era tree, which makes them
valid artifacts of an older build rather than of the tree the audit assumed.

### Re-measured progression, each number read back from the named artifact

| capture | rows | keys | byKind | artifact |
| --- | --- | --- | --- | --- |
| stale pair the audit quoted | 390 | 51 | style 309 / aria 36 / structure 34 / geometry 8 / text 2 / reference-missing 1 | `diff-after.json` |
| round 2 | 121 | 36 | style 107 / geometry 9 / structure 2 / aria 1 / text 1 / reference-missing 1 | `diff-2026-12-03-round2.json` |
| round 3 | 46 | 24 | style 28 / geometry 14 / structure 2 / text 1 / reference-missing 1 | `diff-2026-12-03-round3.json` |
| round 4 | 36 | 20 | style 18 / geometry 14 / structure 2 / text 1 / reference-missing 1 | `diff-2026-12-03-r4.json` |
| round 5 | 36 | 20 | same row set as round 4 | `diff-2026-12-03-r5.json` |
| round 6 | 10 | 8 | style 6 / geometry 1 / structure 1 / text 1 / reference-missing 1 | `diff-2026-12-03-r6.json` |
| round 7 | 5 | 5 | style 2 / structure 1 / text 1 / reference-missing 1 | `diff-2026-12-03-r7.json` |
| round 7 repeat | 5 | 5 | row set identical to round 7, compared field by field | `diff-2026-12-03-r7b.json` |
| round 8 | 9 | 5 | style 6 / structure 1 / text 1 / geometry 1 | `diff-2026-12-03-r8.json` |
| round 9 | 4 | 4 | style 2 / structure 1 / text 1 | `diff-2026-12-03-r9.json` |

Round 8 raises the count while the port moves closer, because the instrument got stricter: the
`recordCount` leg on the reference side was hardcoded to null, so five real rows on the view chip
adornments were filed as one `reference-missing`.

### Capture validity, measured on both sides

- landed URL equals the requested route: `route=/objects/people` in every retained pair.
- the computed-style leg is non-empty: 39 style keys on `gridShell`, and 55/58 (reference) versus
  56/58 (port) nodes carrying a non-empty `style` object in `reference-people-2026-12-03-r7.json` /
  `nudge-people-2026-12-03-r7.json`.
- the two sides resolve the same node set: in round 9 the keys that answer `found:false` are
  `["footerDrag","emptyState"]` on **both** sides, so no row in `diff-2026-12-03-r9.json` rests on a
  node only one side can see. Before round 8 that was not true:
  `rust/tools/capture-record-index.mjs:315` read
  `put('recordCount', isNudge ? q(RULES.recordCount) : null)`, which filed five real view-chip
  adornment rows as a single `reference-missing`. The resolver now walks the view chip's parent on
  both sides, and `dumpNode('recordCount', …)` retains the HTML plus the matched rule, so the pair is
  auditable rather than asserted.
- `emptyState` (`capture-record-index.mjs:320`) is still one-sided in the instrument and stays
  UNPROVEN; the seeded route renders no empty state on either side, so it contributes no row either
  way.

### The three families the audit named

- `gridShell` (5 rows stale): the current pair measures `display:flex`, `flexDirection:column`,
  `width:1340px`, `position:relative` and `role:null` equal on both sides. One row survives,
  `style.minWidth ref="auto" port="1340px"`, and its cause is a container the port does not have:
  the reference reaches 1340 through a content div inside a scroller, while the port pins
  `min-width: var(--record-min-width)` on the shell itself (`assets/style.css:335`). The ancestor
  chains, the reference's matched-rule list and the shape of the fix are in
  `rust/parity/people-index/HANDOFF.md` §5. OPEN.
- the `role` family (36 aria rows stale): no aria row measures in rounds 6 through 9. `role` is `null`
  on `gridShell` and on the head row on both sides. The rows went with the port-only grid roles
  (`e97d53c2`).
- `headPosition` plus the `headCell*` rows (92 stale): the current pair answers
  `headSticky = {position:"sticky", top:"0px", zIndex:"10"}` on both sides, and no `headCell*` key
  measures a row in rounds 7 through 9. The head cells are `div.header-cell…` on both sides.

### One ledger correction

`:9797` states that the sticky band "is claimed CLOSED at `rust/UI_PARITY.md:3719` (item 5) and
`:3313`, which contradicts this capture; that row RE-OPENS". Both anchors are the kanban board header,
not the record-table band: `:3719` is "**Item 5 — one sticky header row above the columns**", citing
`RecordBoardHeader.tsx` and `record_views.rs`, and `:3313` is open-list item 10 with the same
`RecordBoard*` citations. The people-index capture never contradicted them, so nothing re-opens there;
the 2026-12-02 `headPosition` row was the stale build. `:9804`'s blanket "may not be quoted as parity
evidence" applies to the stale pair only; from this section on, the people route is quoted from the
dated r6-r9 artifacts listed above.

### Rows landed on this branch, with what pins each

- shell and title rules: `assets/style.css:335`, `:327`, `:328`.
- toolbar action wrappers around the Filter and Options buttons: `record_index.rs:4298`, `:4319`, with
  `.record-index-toolbar-action` at `assets/parity-cells.css:26` and `align-items` removed from
  `.record-index-toolbar-actions` (`:20`) — the buttons were being blockified as flex items, which is
  what made their `display` rows read `flex` against the reference's `inline-flex`.
- row add-column and last-empty cells: `record_index.rs:1975`, `:1976`, sized by the shared class rule
  at `assets/record-table.css:866` (upstream declares one 32px width for head, body and footer).
- aggregate footer placeholder: `record_aggregates.rs:529` with `assets/record-table.css:884`.
- view chip spacing: `assets/parity-cells.css:362`, `:368` — `gap: 0` on the host and
  `margin-left: var(--t-spacing-1)` on the children, the reference's model
  (`ViewPickerDropdown.tsx:29-39`).
- view chip adornments: the chevron now lives inside the count span
  (`record_index.rs:4221-4225`, rule `assets/parity-cells.css:374`) because upstream nests
  `· {count}` and `IconChevronDown` in one `StyledDropdownLabelAdornments` span, which is where the
  reference's extra 18px of width comes from. Round 9 measures the span at `w=30.83` on the reference
  and `w=30.81` on the port with the same child list (`svg.tabler-icon-chevron-down @340,61 14x14` on
  both), and the key carries no row.
- all of the above are pinned by `the_frozen_column_rules_are_live_and_carry_the_measured_ladder`
  (`record_index.rs:5391`), which reads the declarations out of the shipped CSS so a re-word fails the
  test instead of silently changing the contract.

### Open rows

1. `gridShell | style | minWidth` — `HANDOFF.md` §5, including why it does not ride in on this batch:
   `overflow-x: auto` on a new box makes `overflow-y` compute to `auto` too, which moves vertical
   scrolling out of `main.workspace-main`; the sticky band and the virtualized rows
   (`record_index.rs:1928`, `:1985`, `virtual_range` at `:338`) are measured against the current
   scroller.
2. `row0 | style | position ref="relative" port="absolute"` — the port virtualizes with inline
   `top: index * ROW_HEIGHT`; the redesign is handed over in `HANDOFF.md` §2.
3. `nameChip | structure | tag ref="a._chip_i928o_1" port="div.t-chip"` — `chip.rs` belongs to another
   lane; the additive hunk is `HANDOFF.md` §1. `rust/tools/diff-record-index.mjs:81` prints
   `structure.tag` as `tag.class`, so the hashed class makes the row read worse than the pushed
   condition, which is `a.tag !== b.tag`.
4. `titleHeading | text | ownText ref="People" port=""` — the port renders the label inside an `<h1>`
   (`record_index.rs:1492`, pinned at `:5808`) while `RecordIndexPageHeaderTitle.tsx:35` returns a bare
   fragment, so there is no element to pair. Recorded as a deviation, not a row to chase.
5. `emptyState` — one-sided in the instrument (`capture-record-index.mjs:320`), UNPROVEN.
6. A field the contract does not compare: the r8 style maps show
   `recordCount | textAlign ref="start" port="center"`. The port value comes from the user-agent
   `button` rule because the chip host is a real `<button>` while upstream renders a div
   (`ViewPickerDropdown.tsx:88` `StyledDropdownButtonContainer`). `STYLE_KEYS`
   (`rust/tools/diff-record-index.mjs:15-22`) omits `textAlign`, so this cannot surface as a row;
   adding it would also surface the other button-derived properties.

### Gate hygiene on this branch

`cargo fmt --check -p nudge-front-app` measures clean, and
`cargo test -j 2 --bins -- record_index` in the crate measures 49 passed / 0 failed / 1 ignored against
`CARGO_TARGET_DIR=/tmp/nudge-target-people-index2-host`. The canonical harness was not run: the batch
gate owns it, and this branch is excluded from `rust/tools/test-workspace.sh` by its brief. Local
`main` advanced past this branch's base while the lane ran, so the branch-vs-main diff and this
lane's r9 pair are measurements of the same tree, not of `main`.

## Batch R merge (2026-12-03, main `9d3e430f` -> legs below)

Two legs, one gate:

- `feature/meta-converge-2`: `def539ff` (three real auth roots, `auth_friendly_message`, the H2/H5
  envelope work, 25 files +3,579/−67) and `b927f61e` (the empty-`inviteHash` join, `handlers.rs`
  +28/−3, plus the `auth-roots-227/` and `cmd-menu-233/` evidence and both flip scripts, 44 files
  +10,200/−10). `merge-tree` reported rc 0 for the whole branch against `9d3e430f`.
- `feature/people-index-recapture2`: `89e9332e` (57 files +59,712/−232).

`rust/UI_PARITY.md` was the only conflicted path; both sides appended to the tail, so the resolution
keeps main's batch N/O verdict blocks and this section is preserved verbatim ahead of the new one.

### #232 landed with the merge (measured, not inferred)

`python3 rust/tools/api-surface-diff.py --differ-fidelity-selftest` on the merge tree failed with the
pre-merge fixture: `FAIL fidelity: message of a constructed error cites the shared envelope writer
instead of the line that wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:170'`
(rc 1). The fixture cited `"Page layout widget not found"`, a literal `def539ff` deleted —
`widget_not_found` now builds a `format!` template (`page_layouts.rs:241`) and `not_found` sets the
friendly string to `"An error occurred."` (`page_layouts.rs:215`). The re-point uses the
`INVALID_PAGE_LAYOUT_DATA` family (`page_layouts.rs:607` message, `:296` subCode, `:297` friendly
string), the one family whose three literals each appear on exactly one indexed line, so
`--differ-fidelity-selftest`, `--route-selftest`, `--enum-selftest` and `--deprecation-selftest` all
measure rc 0 on this tree.

Two consequences for the ledger, both open until the post-batch re-measure (#257) rewrites them:

- rows that cite `page_layouts.rs:217` / `:219` as the port half of a widget-not-found envelope are
  stale pins on deleted lines — the batch L captures (`UI_PARITY.md:6410`, `:6413`,
  `parity/backend/api-surface-diff-2026-12-03-batchL-round4*`) still carry them.
- the not-found family can no longer anchor its `userFriendlyMessage` at a construction site at all:
  the string the port now answers is the same literal the shared writer carries, so
  `value_line` returns the first indexed file that quotes it (`metadata/api/errors.rs:96`). This is
  why the fixture moved to a family with unique literals rather than staying on not-found.

### Instrument write surface, recorded the hard way

`api-surface-diff.py --ledger-only` is not read-only: it rewrites the ledger block in
`rust/UI_PARITY.md` and re-renders `rust/parity/backend/api-surface-diff-2026-12-03-ledger.md`
(14 insertions / 5 deletions on that file, including new wording for the union fidelity classes)
from the committed capture, which mixes an old measurement with the current templates. The
`rust/UI_PARITY.md` change was undone by re-creating the conflict with `git checkout -m` and
re-resolving; the ledger markdown was reverted with `git checkout --`. A re-measure owns those
blocks, not a re-render.

### GraphQlError reached exactly 128 bytes (batch R main-side repair)

The batch R clippy leg reported 586 `result_large_err` errors (`/tmp/batchR-clippy.log`), all on `Result<_, GraphQlError>`.
Measured cause, with a rustc array-length probe rather than arithmetic: `size_of::<GraphQlError>()` is 128 on the merged tree and
120 at `9d3e430f`, and `size_of::<serde_json::Value>()` is 72 because `serde_json` is resolved with `preserve_order`
(`rust/Cargo.toml:45`). The merged `sub_code_for_rest_only: bool` therefore cost a full alignment unit and crossed the
lint threshold for the whole crate at once. Repair: `pub extensions: Box<Value>` (`rust/crates/server/src/metadata/api/errors.rs:25`,
the same idiom the `locations: Option<Box<Value>>` field already carries) plus `Box::new` at the four sites that assign the
field directly — `ai/errors.rs:329`, `query/entry/graphql.rs:516`, `:532`, `:553`. Representation only: no envelope key, message,
or status changes, and the edit is line-neutral so the differ's `errors.rs:<line of fn to_json>` anchor stays at 170.
Re-measured on this tree: `cargo clippy -j 2 --workspace --all-targets -- -D warnings` rc 0 with one
`Checking nudge-server` line and zero `result_large_err` hits (`/tmp/bR-fix.log`).

Process finding recorded alongside it: the batch Q clippy leg printed 0 `Checking` lines and finished in 1.22 s, so that
leg replayed the warm cache and its green never measured the tree. The gate chain now touches the crate root and refuses
to stamp `CLIPPY_RC=0` unless the log contains a `Checking nudge-server` line (task #263).

### Batch R harness leg: two stale envelope pins, re-pointed at the measurement

The first batch R harness leg measured `HARNESS_RC=101`, `passed=3252 failed=2`
(`/tmp/batchR-harness.log:3303-3327`): `collections.rs:1283` and `roles.rs:1715` still asserted
`data == Value::Null` for `getPageLayout`, which the merged nullable-root arm
(`metadata/api/handlers.rs:284`, from `def539ff`) answers with keyed partial data. `service.rs:5529`
and `selection.rs:15979` already pinned the keyed form, so the tree carried two contracts for one
writer.

A fresh read-only reference capture decides which half is stale
(`rust/parity/meta-converge/h2-envelope-2026-12-03/main-recheck-*`): `getPageLayout` is declared
`PageLayout` and answers `{"getPageLayout": null}`, while `getPageLayoutTab` (`PageLayoutTab!`) and
`getPageLayoutWidget` (`PageLayoutWidget!`) answer `null` — the nullability texts were read out of the
reference's own leaf-rule message because that plane serves no introspection, and they match the
port's `ROOT_TYPE_TEXTS` (`selection.rs:4607-4611`). So the pins moved to the measured literals, the
two `Value::Null` expectations for the non-null roots stayed, and nothing was relaxed: each assertion
still compares the whole `data` value, so a flip of `handlers.rs:284` turns it red
(`bash rust/parity/meta-converge/flip-h2-h5.sh`, f1 arm).

### OPEN — the port accepts a `UUID!` variable where the reference declares `String!` (1 root measured)

Measured both sides on `getPageLayout` (`main-recheck-reference-errorbodies.txt`,
`main-recheck-stale-pins.md`):

- reference: `http 200`, **no `data` key**, `GRAPHQL_VALIDATION_FAILED`,
  `Variable "$id" of type "UUID!" used in position expecting type "String!".`, two `locations`;
- port: serves the document through to `NOT_FOUND`.

The rejecting code exists (`validate_arguments` `selection.rs:12238`, `position_compatible`
`selection.rs:11722`, `ARG_SPECS` entry `selection.rs:5233`) and the same message is pinned for
`deleteView` at `selection.rs:12913`, so the variable check is reached for some roots and not for this
one. The deciding call site is unmeasured — that is the task, not the message text. `is_validated_root`
(`selection.rs:12539`) has no production caller, only `selection.rs:12754-12762`.

### The gate chain is now a tracked script (#263)

`rust/tools/gate-batch.sh <batch>` runs the same three legs the /tmp chains ran —
`cargo fmt --all --check`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`,
`bash rust/tools/test-workspace.sh` — and echoes `FMT_RC` / `CLIPPY_RC` / `HARNESS_RC` into
`/tmp/gate-<batch>-chain.log`. Two invariants the batches kept losing: the clippy leg touches
`crates/server/src/lib.rs` and forces `CLIPPY_RC=99` when the log has no `Checking nudge-server` line (the
batch Q leg replayed the cache in 1.22 s and its green measured nothing), and the script writes only
`/tmp/gate-<batch>-legs-green` — the `-done` marker that parked lanes release on belongs to the caller, after
the verdict commit and a `PUSH_RC=0`. Nothing in it commits or pushes.

### Batch R gate verdict (2026-12-03, tip cfb9abb9)

Canonical legs on this tree, each rc echoed into `/tmp/batchR-gate.log` by the leg itself:
`cargo fmt --all --check` rc=0, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`
rc=0, `bash rust/tools/test-workspace.sh` rc=0 with passed=3254 failed=0. Starting tip was `fdf7d9de`
(origin/main was `9d3e430f`). Differ re-measure deferred to the #257 hand leg because the tool writes
the ledger block from the artifact in `OUT_DIR`.

## Batch S (2026-12-03): three legs merged, one gate

Composition, each merge measured with `git merge-tree --write-tree main <branch>` BEFORE merging, and the
landed content confirmed by diffing the produced tree against main rather than trusting the branch's own
report. All three answered rc=0 (clean), and the `.rs` delta of the whole batch against the pre-batch tip
`05e0fbce` is exactly four files:

| leg | branch / tip | what the merge actually landed |
|---|---|---|
| `4c4fe268` | `feature/app-behavior-recapture` `b9c81a56` | 0 `.rs`; 361 paths under `rust/parity/` (78 new) plus `+213`/`+41` lines on the two capture tools |
| `59a034b6` | `feature/workflow-wake` `dad6b8bf` | 0 `.rs`; 16 new paths under `rust/parity/workflow-wake/` |
| `4ae049a9` | `feature/chat-surface` `5330a131` | `pages/chat.rs` +753 (new), `layout.rs` +21/-x, `pages.rs` +13, `app.rs` +4 |

`feature/workflow-wake` landing 0 `.rs` is the confirmation of its own last two commits: the wake block
reached main through batch N (`450375f3`), so the branch carries byte-identical `workflow/**` content and
only its evidence was missing. Diffing `05e0fbce` against the branch on that path returns nothing for
`wake.rs` and `pending_wake_up.rs`, which is the proof, not the commit message.

`feature/md-error-envelope` (`d8af725c`) is NOT in this batch: `git merge-tree --write-tree main
feature/md-error-envelope` answers rc=1, its unique surface is +616 lines inside `metadata/api/**`, and
that path has one owner (the meta-converge lane). It stays held for its command-menu rows only, and the
question handed to the owner is which of those rows are genuinely absent from main after batch R, with
`file:line` on main's side.

## Batch S leg 1 — six app-behavior scenarios, two-sided AND route-proved (#244, closes the #216 guard row)

Full rows in `rust/parity/app-behavior/LEDGER-ROWS.md`; artifacts under `rust/parity/app-behavior-2/`
(`_INDEX.txt`, per-scenario `*-compare.json` + `*-summary.txt`, `_raw/` per-side captures). One serialized
pass at `tool=8e3c7de9`, four legs (`port light`/`ref light`/`port dark`/`ref dark`), six scenarios,
`reps=5`, `rc=0` each, `end 08:55:33` in `/tmp/recap-master.log`; every leg header carries `tool=<sha>`.

| scenario | ref / port found | off-set rejects | landed shapes | verdict |
|---|---|---|---|---|
| command-menu | 5/5 both themes both sides | 0 | `{"/objects/people":5}` | two-sided + route-proved for existence/route/close; node-level style leg OPEN |
| modal | 5/5 | 0 | `{"/objects/people":5}` | two-sided + route-proved + timed both themes; label-box style row OPEN |
| side-panel | 5/5 | 0 | ref `{"/objects/people":5}`, port `{"/objects/people/:id":5}` | behavior CLOSED as equivalent; URL encoding OPEN, focus-on-open OPEN |
| drag | 5/5 | 0 | `{"/objects/people":5}` | two-sided + route-proved for the gesture; reference drop/settle leg unmeasured |
| toast | 5/5 | 0 | `{"/welcome":5}` | two-sided + route-proved + timed; the paired node agrees on 41 of 42 props (`z-index` 10002 vs 2147483647, OPEN) |
| focus | 5/5 | 0 | `{"/objects/people"}`, 15 hops both sides | order + ring widths two-sided; no timing path exists in this tool |

Total off-set landings 0 of 120 reps, no leg discarded, the `ROUTE_MISMATCH` guard never fired. This is what
`UI_PARITY.md:10019`'s five-scenario round could not claim, and the row at `:10070` ("two-sided but not
route-proved") is superseded by this pass.

Re-measured from `_compare.json` (12 pairs = 6 scenarios x 2 themes, read whole at 10:20Z), so the style leg
has a number instead of a prose claim: 5 scenarios carry a style leg (focus does not), 10 pairs x 42 compared
properties = **420 comparisons, 92 differing, 328 same**. Per pair the differing counts are command-menu 15,
modal 11, side-panel 8, drag 11, toast 1 (identical in both themes). Paired node counts ref/port: command-menu
578/358, modal 176/157, side-panel 60/124, drag 13/42, toast 19/19. Rect: side-panel and toast agree exactly
(`[1040,0,400x900]`, `[1132,834,296x54]`), modal differs only in y (120 vs 127, +7 px), drag only in x
(471 vs 483, +12 px), and command-menu's reference target resolves to the full-viewport container
`[0,0,1440x900]` while the port target is the panel `[1040,0,400x900]` — a target-selection residual, not a
measured style gap. Enter timings (ms, ref vs port): modal 181.6/164.3 light and 188.8/151.9 dark, side-panel
277.2/314.2 and 276.8/315.0, toast 517.9/523.5 and 491.8/514.7; the reference has no `enterMs` for
command-menu and no `exitMs` for drag, so those two timings stay one-sided. Focus: 15 hops on both sides,
7 tag-match, 0 exact-match.

The four claims that are NOT closures, with the port anchors:

- The command-menu pair resolves the reference palette only through the structural fallback
  (`cap=fallback:portal-root-of-focused-input`) onto the portal container `[0,0 1440x900]` with `all / 0s`:
  measured 0 of 578 nodes in that subtree carry `position: fixed|absolute` on either theme. The reference's
  panel box is one level deeper than the pinned selector, so its geometry/open latency stays source-derived
  (`command_menu.rs:1078`, `assets/style.css:616-617`). Instrument row, not a port finding.
- Modal label box: the port's option label is `flex: 1` with no cap (143 px constant) against the
  reference's content-width `max-width: 100%` — `record_index.rs:1518`, `assets/record-table.css:554-559`.
  2-3 of 42 props differ on 17 text-paired nodes and they are the same three. One-line CSS fix, OPEN.
- Side-panel URL encoding: the port writes `/objects/people/<uuid>` (`record_index.rs:1913` →
  `side_panel.rs:185`, mounted at `layout.rs:1121` — the anchor corrected in `b9c81a56`; `:564` is the
  `openRecordIn` storage-key writer, not the mount), the reference keeps `/objects/people` and encodes the
  panel in `?panel=…`. Both shapes are legal so neither side is rejected; this is a real divergence for
  shareable URLs and back-history. Focus-on-open also differs: reference leaves `body` focused, port lands
  on `button.side-panel-icon-button` (`side_panel.rs:481`), and the port's panel title is `cursor: auto`
  where the reference is `pointer` (`side_panel.rs:461`).
- The `/inbox` redirect mechanics: upstream uses React `<Navigate … replace />`
  (`InboxPage.tsx:229-231`, flag off) while the port pushes
  (`utility.rs:40-48`, `:90-98`), so back-history differs. Not observable in these captures; OPEN.

Ceilings stated on the evidence: reference class names are emotion hashes so pairing is by visible text;
millisecond columns include the harness poll interval (`firstDetectedMs` is the honest lower bound); the
focus leg has no open/exit timing path at all; the reference's `recordMode` reads
`SIDE_PANEL,USER_CHOICE|SIDE_PANEL|RECORD_PAGE` as the union across that leg's requests, so the comparable
fact is that `SIDE_PANEL` is present on both, not that the strings are equal. `non-read ops seen: ref=[]
port=[]` on every scenario summary — no write reached the reference.

## Batch S leg 2 — the wake block is on main; the behaviour half stays a ceiling (#220 CLOSED, #222 schema-only)

Correcting the two stale lines this pass inherits — `UI_PARITY.md:9697` ("`#220` second half (the wake queue
has no consumer)") and `:9754` ("the `#220`/`#222` wake wiring … remain OPEN") — both were true on the tree
they were written on and are no longer true on main:

- #220 CLOSED. `dispatcher.rs:685 install()` spawns `run_workflow_job_consumer`,
  `run_workflow_wake_job_consumer` and `run_overdue_wake_up_sweeper` (`:703-706`); a TIME/ANSWER arm becomes
  a `core."pendingWakeUp"` row through `executor.rs:191-232` → `pending_wake_up.rs:arm_wake_up`
  (`ON CONFLICT ("ownerType","ownerId","ownerKey")`); the consumer path is
  `wake.rs:455 drain_workflow_wake_queue` → `:250 resolve_wake_job` → run job `{run_id}:wake:{wake_up_id}`;
  the resumed run selects entry mode `"awaited"` at `executor.rs:272-309`; the driver feeds the output back
  at `runner/execute.rs:337-343`; waits are cancelled at `executor.rs:144`; overdue wake-ups are swept at
  `wake.rs:557` (300 s period, 5 min grace, batch 1000). Event wake-ups are produced:
  `schedule_event_wake_ups` is imported at `dispatcher.rs:44` and called at `dispatcher.rs:278`.
  `consumers.rs` was not touched, so the events-queue owner has nothing to apply.
- #222 CLOSED for the schema, CEILING for behaviour. The reference DDL
  (`rust/parity/workflow-wake/reference-pending-wake-up-ddl-2026-12-03.txt`) matches the port baseline
  `migrations/core/20260101000100_core_baseline.sql:1515` column-for-column including
  `UQ_PENDING_WAKE_UP_OWNER` (`:2824`) and both supporting indexes (`:3302`, `:3306`). Wake-ups are not a
  GraphQL surface on either plane: 0 type names containing `wake` among the reference's 651 core and 718
  metadata type names (`reference-wake-surface-2026-12-03.json`, re-measured 10:20Z — the scan lists 16 core
  and 25 metadata `*WorkflowRun*`-family names, none of them a wake-up type; an earlier draft of this row
  quoted 664/730, which is not what the artifact holds), `PendingWakeUp` resolves to null on both, and
  `workflowRuns` answers 0 rows on both. The census counted 63 workspace schemas carrying a `workflowRun` table with
  **0 run rows**, 0 rows with `state.stepInfos[*].wait` set, 0 `core."pendingWakeUp"` rows and 0 WAIT-family
  steps among its 2 stored workflow versions — the live reference has never executed a workflow, so a
  two-sided behavioural capture is unobtainable under the read-only rule. Do not read #222 as behaviourally
  verified.
- `resolve_answer_wake_up` no longer exists: the adopted `wake.rs` (967 lines, was 614) dropped the
  ANSWER-resolution path, which leaves ANSWER a dead condition — no action builder emits it, and
  `condition = 'ANSWER'` rows carry `resumeAt IS NULL` so the sweep's `WHERE "resumeAt" <= now()` never
  selects them.
- 7 of the reference's 23 `WorkflowActionType` values still fall through to `ActionOutput::system_failure`
  at `actions/live.rs:767-789`: `CODE`, `LOGIC_FUNCTION`, `MCP_TOOL`, `SEND_CHAT_MESSAGE`,
  `CREATE_CALENDAR_EVENT`, `AI_AGENT`, `CLASSIFY`. Feeds #159 (a); `AI_AGENT` waits on the #203 seam,
  `MCP_TOOL` on the MCP client.
- Port `/metadata` answers introspection queries with introspection disabled where the reference does not.
  Outside this block, recorded as an open row.

## Batch S leg 3 — `/chat` is a real surface, the last `StubPage` arm is gone (#235 partially closes, #201 two-sided on the UI plane)

Full rows in `rust/parity/chat/LEDGER-ROWS.md`; artifacts under `rust/parity/chat/` (`reference/` = 24 files:
7 `-dom.json` + 7 screenshots + 10 json of ops/summary/style-probe/wire, and the non-uuid splat leg is
light-only so it is not a two-sided pair; `port/light` + `port/dark` + `port/cmp` against bundle
`chat-bc5be130a53e0938.css`, `port/markers.txt` with the gate and flip rcs, `port/roots-table.md` built by
`roots-table.py`).

- Route: `<Route path=path!("/chat/*rest") view=ChatPage />` at `app.rs:326`, `/inbox/*rest` →
  `InboxRedirect` at `:327`. `grep -rn StubPage crates/front-app/src/` on the merged tree returns ONE
  match and it is the pin (`pages/chat.rs:751`, `assert!(!app.contains("<StubPage title=\"Chat\" />"))`),
  so production has zero stub arms. The 4-arm list at `UI_PARITY.md:9744-9746` is a batch-M-era measurement
  of `app.rs:301/:302/:316/:321` and is superseded.
- DOM inside `div[data-page-surface="main"]`: reference 134 nodes = port 134 on `/chat`, 6 deltas per theme
  and all six are drawer-shell wrappers (`width 1220px vs 1219px`, rect `[220,0,1220,900]` vs
  `[221,0,1219,900]` on the three outermost divs). Thread pairs 32 = 32 with those 6 plus the parked
  `chat-actions-portal` x `[1428,-9999]` vs `[1440,-9999]`.
- Pixel pairs (DPR 2, max-channel tolerance 2 after p3→sRGB): `/chat` light 15,234 px (0.002939) /
  dark 21,872 (0.004219); thread light 15,090 (0.002911) / dark 21,739 (0.004193).
- Non-uuid splat `/chat/not-a-uuid` renders the new-thread surface on BOTH sides; the `is_thread_id`
  classes (`chat.rs:33`) split the way the reference does.
- Applied and pinned: the progress-ring geometry (`rotate(-90deg)`, the `color-mix` track stroke, from the
  reference `ProgressRing.module.scss:14`/`:22-31`), the send-disc `corner-shape: round` opt-out scoped to
  `.chat-icon-button--send` (injection probe 648→0 px; the same injection on prompt buttons 8→2,369 and
  header buttons 0→1,824 is why it must stay scoped), and the avatar `-webkit-mask-size` data-URI masks
  (pins newline-anchored at `chat.rs:722-724` after round-1 leg G proved a blind `contains`).
  `send-disc`/`header`/`greeting` crops = 0 on both themes.
- 14 chat tests + 11 layout tests (`GATE_ALL_RC=0`); 11 product flips each red at rc 101 with `running 14
  tests` actually matched, leg L restored green (`port/markers.txt` round 2).
- `/metadata` AI roots over this surface remain a CEILING plus two PORT-ONLY wording rows: the reference
  answers `PERMISSION_DENIED` on `GetAiChatUsage`, `GetAgentChatOpenThreadsSummary`, `ChatThreadProbe`,
  `ChatMessagesProbe`, `AgentChatChannelsFlat` while the port either rejects the 2-root document
  (`metadata/api/graphql.rs:256` and `:304`, message built at `:379-384`) or answers with stub data
  (`service.rs:11915` `agentChatChannels`, `:11920` `agentChatOpenThreadsSummary`, `:12035` `chatMessages`,
  all `StubRootKind::Query`) or checks thread existence before the entitlement gate (`ai/thread.rs` via
  `handlers.rs:254`). The anchors in the lane's draft (`service.rs:11666`/`:11671`/`:11786`,
  `handlers.rs:253`) predate batch R and do not resolve on this tree. `AgentChatChannelsProbe`
  is byte-identical. The two wording rows are the missing did-you-mean hint (`#169` family):
  `ai/mod.rs:34` emits `Cannot query field "{name}" on type.` with neither the `Query` type name nor
  suggestions. The entitlement strings themselves already exist at `ai/errors.rs:77-78`.
- Open residuals, with what each needs: 7a the avatar idle-blink (reference capture is mid-animation
  `_defaultIdle_15z29_1` 5.19 s; the port renders a static face — needs the keyframe text from the reference
  bundle CSS, not a DOM re-capture), 7a' tier pill 38/38 px (bar width `3.1875px` vs `3.2px`), 7a'' composer
  glyph rasterization 13/12 and 8/22 px (text advance), 7b shell band 788,468 px light / 45,547 px dark
  (drawer 1220 vs 1219 and `#F9F9F9` vs `#FCFCFC` — pre-existing shell residual, not this lane's), 7c the
  parked portal 12 px, 7d favorites hrefs (fixture divergence), 7e per-load `base-ui-*`/`radix-*` ids
  excluded from pairing, 7f total document node count 239/217 vs 288 (counted, not compared). 7d' records
  that `compare-chat-dom.py` whitelists `class`/`href` and does not store `stroke`/`transform`/`mask*`/
  `animation*`, so a future mask or animation regression is invisible to the differ — those properties came
  from `style-probe-light.json` and the live injection probes instead.

## Batch S canonical gate verdict + coordinator re-measure (2026-12-03, tip `4ae049a9`)

Gate chain `/tmp/gate-S-chain.log`, judged only from the rc markers it echoes: `FMT_RC=0`, `CLIPPY_RC=0` with
exactly one `Checking nudge-server` line (the anti-cache assertion from batch R), harness precheck
`free_kib=32937424`, `HARNESS_RC=0` `passed=3266 failed=0` at 09:56:02Z, marker `/tmp/gate-S-legs-green`.

Added leg, because the canonical gate has no wasm target (`tools/test-workspace.sh` builds and tests the
workspace only): `sh rust/tools/build-frontend.sh` → `/tmp/gate-S-wasm.log` carries `WASM_RC=0` at 09:57:58Z
with `WASM_RC=99` pre-seeded, and the build log shows 19 `Compiling` lines,
`Finished release profile [optimized] target(s) in 3m 26s`, and `crates/front-app/dist/` rewritten
(`index.html`, `nudge_front_app-0e6a636417c01757_bg.wasm`, 8,719,237 bytes). The Leptos code this batch merged
therefore compiles for `wasm32`, which the harness alone would not have proved.

Re-measured the three legs' evidence by reading the artifacts whole rather than trusting the lane reports:

- app-behavior: `_compare.json` holds 12 pairs, 420 style comparisons / 92 differing / 328 same, and
  `refOffRoute` + `portOffRoute` are empty in all 12.
- chat: 6 cmp artifacts, `reference_nodes == port_nodes` in every one (134/134 on `/chat`, `/inbox` and the
  bad-splat pair, 32/32 on the thread pairs), `delta_count` 6/6/6/7/7/6 split into `geometry` + `style` only;
  `port/markers.txt` shows `FMT_RC=0`, `CLIPPY_RC=0`, `CHAT_RC=0` (14/14), `LAYOUT_RC=0` (11/11),
  `GATE_ALL_RC=0`, flips A-K all `rc=101`, and `GREEN_RC=0` with `running 14 tests — 14 passed`.
- workflow-wake: census 63 reference schemas carrying `workflowRun` with 0 rows, 0 `core."pendingWakeUp"` rows,
  2 stored versions with 0 WAIT-family steps; port side 20 of 23 workspace schemas carry the table. Mount chain
  re-verified on THIS tree: `lib.rs:85` → `consumers.rs:29` (`consume=false`) and `consumers.rs:73`
  (`consume=true`) → `dispatcher.rs:685` `pub fn install(state: AppState, consume: bool) -> bool`, `:699`
  `if consume {`, `:704-706` the three consumer spawns. The behaviour pins are `wake.rs:721`, `:799`, `:871`
  inside `mod db_tests` (declared at `:608`).

## Batch S open rows created by that re-measure

- #266 toast stacking order: the paired toast node agrees on 41 of 42 properties and differs on `z-index`,
  reference `10002` vs port `2147483647`, in both themes. Within the same pass the port uses `21` for
  command-menu and side-panel and `2147483647` for modal and drag, so there is no single stacking scale to
  copy — the reference's own container scale has to be read before a value is chosen.
- #267 the wake contract IS two-sided, and two of its seven legs are blocked by the port's own introspection
  refusal. `wait-contract-2026-12-03.json` carries a `port` side and a `reference` side with 7 legs each (the
  lane row claiming it "records the port's own contract only" is wrong). `wake-up-type-on-core`,
  `workflow-run-read` and `workflow-run-status-enum` MATCH byte-for-byte. Of the four DIFFs, two are not shape
  gaps: the port answers `GRAPHQL_VALIDATION_FAILED — GraphQL introspection has been disabled` where the
  reference returns data (`wake-up-surface` 534 B port vs 40,251 B reference; `workflow-action-type-enum`
  537 B vs 668 B). `core-wake-up-surface` differs at 39,075 B vs 41,286 B, and `workflow-run-shape` differs
  with both sides answering, starting from different first fields (`id` on the port, `updatedBy` on the
  reference). The existing open row about `/metadata` disabling introspection now has a measured cost: 2 of 7
  wake-contract legs cannot close until it does.
- #268 anchor correction, documentation only: the `4c4fe268` merge subject says the side panel mounts at
  `layout.rs:1121` and that `:564` writes the `openRecordIn` storage key. On this tree
  `<RoutedRecordSidePanel />` is at `layout.rs:1128` (`:1121` closes an `A` element inside the workspace menu),
  and `layout.rs` contains no `openRecordIn` at all — that key lives at `auth.rs:486`, `settings.rs:37` and
  `settings.rs:1781`. No code change; the ledger text is what was wrong.
- Provenance correction for this batch's own audit trail: before writing the sections above the coordinator
  cited `rust/parity/app-behavior/captures/2026-12-03-b/`, a `pair-deltas.json`, and "the batch S ledger
  sections were never written". All three are false — no such directory or file exists (the app-behavior tree
  is `app-behavior/` with 31 tracked files plus `app-behavior-2/` with 468 tracked files and 0 untracked, of
  which this batch's merge contributed 361 paths), and the batch S sections were already at
  `:10544` and below. Six anchors inside them were stale and are patched above. This is the failure mode #262
  (stamp `measuredAt` + port sha into the artifacts) is meant to make self-evident.

## #262 landed: every capture pair now reports its own provenance (2026-12-03, main tip `6d5a0136`)

`rust/tools/capture-app-behavior-2.mjs:24` resolves the port sha from the checkout the tool runs in
(`LANE_SHA` still overrides) and emits it with `shaSource` at `:1805`.
`rust/tools/capture-app-behavior-2-diff.mjs:59-99` reads `meta.{at,sha,origin,tool}` per leg, compares the
port leg against the tip being measured, and writes the verdict into every pair json, every
`<scenario>-<theme>-summary.txt`, and a new `<root>/_PROVENANCE.txt` (`:624`). Verdicts:
`PROVENANCE_MISSING` > `STALE_PORT_SHA` > `LEG_SHA_DISAGREE` > `PAIR_SKEW` (>6 h) > `FRESH`.

Measured, browser-free, against copies of the tree (log `/tmp/prov-legs.log`): main's 12 pairs report
`STALE_PORT_SHA=12` because they were stamped `8e3c7de9` while the tree is `6d5a0136`, and the style tally did
not move (`420 compared / 328 same / 92 differing`), so the field is additive. The same artifacts flipped to
`FRESH=12` after rewriting only the stamped sha, which is the control that shows the STALE verdict is a
measurement and not a default.

OPEN (blocks merging a pending re-capture): two command-menu pairs taken in the same UTC window disagree -
main's `42/27/15` differing properties per theme (port origin `:3081`, `sha=8e3c7de9`) versus
`29a57cf9`'s `42/34/8` (port origin `:3041`, `sha=None`). The branch set reports no build, so its apparent
improvement cannot be attributed to a port change and it is **held, not merged**; see
`rust/parity/provenance/PROVENANCE-262.md` for the re-capture acceptance conditions. #216(c)/(d) stay open.

## #267's blocking cause is a port-side contract gap, measured (2026-12-03, main `728ecd09`)

The two wake-contract legs recorded as "blocked by the port's own introspection refusal" are now attributed to
a specific deviation rather than an evidence ceiling: the reference answers introspection over `/metadata`
(`{ __schema { queryType { name } } }` -> HTTP 200, 52 B with `data`; `__type(name:"WorkflowActionType")` ->
1,649 B with **23** `enumValues`), and the port refuses both (`339 B` / `494 B` / `497 B`, `errors` only,
`GRAPHQL_VALIDATION_FAILED`). Refusal built at `metadata/api/selection.rs:12421`, pushed from `:12475` and
`:12526`; pinned by `disabled(...)` assertions at `:15399`, `:15455`, `:15474`, `:15511`, `:15524`, `:15531`.
The two blocked legs' port bodies contain that message verbatim
(`rust/parity/workflow-wake/wait-contract-2026-12-03.json`: `wake-up-surface` 534 B vs 40,251 B,
`workflow-action-type-enum` 537 B vs 668 B), so #267 can only reach 7/7 after this is ported. Probe method, the
reference's core-plane answers, and the failed port-core mint are in
`rust/parity/backend/metadata-introspection-2026-12-03.md`. OPEN, assigned to the `metadata/api/**` owner
(meta-converge lane) because the fix edits `selection.rs`.

## Batch T gate: green on main `7e378b07` (2026-12-03, measured at 10:59:34Z)

`feature/wf-step-types` (`6c805f35` + the evidence commit `f2715a6d`) merged with `--no-ff` as `7e378b07`:
`rust/crates/server/src/workflow/actions/exec.rs` +230, `.../live.rs` +244, `.../tests.rs` +321,
`rust/parity/workflow-steps/flip.sh` +109 (884 insertions, 20 deletions). `git merge-tree --write-tree`
against main exited 0, so no conflict resolution was involved and no ledger row was lost.

Canonical gate, one run, on the merged tree (`/tmp/gate-T.log`, 3,360 lines, from `rust/`):
`FMT_RC=0`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings` `CLIPPY_RC=0`, the explicit
`-p nudge-server` proof leg `CLIPPY2_RC=0` (#263), and `bash rust/tools/test-workspace.sh` `HARNESS_RC=0`
with 11 suites reporting `test result: ok`, 3,276 assertions-passed counted across them, the largest being
`2471 passed; 0 failed` in 215.00 s, and zero `test result: FAILED` lines in the log. No wasm leg: the batch
touches no `front-*` crate, so `sh rust/tools/build-frontend.sh` was not part of this gate.

Non-vacuity evidence for the one step type that landed: `FLIP_RED_RC[SEND_CHAT_MESSAGE]=101` with
`a_live_send_chat_step_writes_the_thread_once_and_returns_its_id ... FAILED` (`80 passed; 1 failed`) and
`FLIP_GREEN_RC[SEND_CHAT_MESSAGE]=0` (`81 passed; 0 failed`), five pairs, in `/tmp/wf-steps-flip.log` with the
raw legs in `/tmp/flip-red-SEND_CHAT_MESSAGE.log` and `/tmp/flip-green-SEND_CHAT_MESSAGE.log`. All five pairs
pin the SAME test, so they re-run one leg rather than establishing five; the step is proven by one pair.
`rust/crates/server/src/workflow/actions/live.rs:851` is the dispatch arm that reaches
`run_send_chat_message`, and `:688` / `:692` consume `CHAT_AWAITED_TOOL_CALL_MESSAGE` /
`CHAT_METADATA_MESSAGE`, so nothing landed as an unreached runner (the dead-code warnings in the red log
predate that arm).

Step-type census after this merge: of the 23 names in `WORKFLOW_ACTION_TYPE_NAMES`
(`rust/crates/server/src/workflow/actions/settings.rs:33-51`), 17 have a dispatch arm in `live.rs:833-852` and
6 still reach `other => ActionOutput::system_failure(...)` at `:853`. Three of those six are the recorded
carve-out (#269: `CODE`, `LOGIC_FUNCTION`, `MCP_TOOL` — the running reference refuses them). The remaining
three are open work, handed to `feature/wf-steps-2`: `CREATE_CALENDAR_EVENT`, `CLASSIFY`, `AI_AGENT`.

## Batch X gate verdict (2026-12-04, tip babc01ee, measured 2026-12-04T00:19:23Z)

Five lanes folded onto `origin/main` `8cfadf7a` in one batch: `277876c6` (feature/core-introspection), `116d4fb9` (feature/wf-steps-2), `18910ff6` (feature/tz-source-wiring), `b904fb0c` (feature/rest-dispatch), `babc01ee` (feature/meta-converge-2). `git diff --shortstat 8cfadf7a babc01ee` = 380 files, +131,847 / -289; the Rust half is 14 files, +2,009 / -179, and `rust/tools/api-surface-diff.py` carries +972 of that.

Canonical gate, one run of `sh rust/tools/gate-batch.sh X` on the merged tree, raw markers verbatim: `FMT_RC=0`, `CLIPPY_RC=0`, `WASM_CLIPPY_RC[nudge-front-core --lib]=0`, `WASM_CLIPPY_RC[nudge-front-ui --lib]=0`, `WASM_CLIPPY_RC[nudge-front-app --bins]=0`, `HARNESS_RC=0`. The harness leg reported 11 `test result:` lines, `passed=3383 failed=0`, zero `test result: FAILED` lines and zero `... FAILED` lines. Logs are tracked under `rust/parity/batch-x/gate-2026-12-04/` (chain, fmt, clippy, the three wasm legs, harness, `rc-markers.txt`). Each wasm leg proves it linted rather than replaying a warm cache — the leg is rewritten to rc 99 unless its log carries a `Checking <pkg>` line (`rust/tools/gate-batch.sh:26-29`), and all three reported one checking line.

Environment event inside this gate, recorded so the marker is not read as a clean run: the `cargo test` leg finished at 07:13:12 local (last line `Doc-tests nudge_server`), after which `rust/tools/test-workspace.sh` never returned. Its `EXIT` trap calls `docker rm --force nudge_test_redis_12168` (`rust/tools/test-workspace.sh:15-22`) against a Docker VM that answers nothing (`curl --unix-socket /var/run/docker.sock …/_ping` → HTTP=000), so the client blocked indefinitely and no batch marker could be written. Two hung `docker rm` clients were killed (pid 35596, then 45129 — the second was the trap's next line, the metadata container); the trap then reached `kill "$app_pid"`, the harness's own server on :3040 exited, and the script returned. `cargo test --workspace -- --test-threads=1` is the last command of that script (`:184`) and both `docker rm` calls are `|| true`, so `HARNESS_RC=0` is cargo's own exit status and not a status produced by the cleanup. Not done: neither test redis container was removed, so `nudge_test_redis_12168` can still exist inside the VM until Docker is restarted (task #299, user's call).

What batch X does not yet prove — the ledger re-measure. `:3001` is down (fresh probe writing to a new file: HTTP=000, `time_connect=0.000000`, no listener), so the generated block above still carries the pre-batch-X baseline `138 rows / 129 API divergences / 92 groups` measured `2026-12-03-dcaf4d79-seeded`. This batch carries #249 (17 `metadata/error error-hasLocations` rows) and #281 (12 `rest-framing` rows), so the post-X figure should land near 109 rows; that is a prediction, not a measurement, and stays unpublished until `sh rust/tools/measure-batch-ledger.sh` can reach the reference.

Open after this batch, with the lane that owns each: 47 `field-deprecated` / `input-field-deprecated` / `root-field-deprecated` rows plus the 9 `deprecation-unmeasurable` markers → #292 (deprecation lane) and #293 (core-introspection); 37 `/auth/*` `route-extra` rows → #296 (auth-transport lane — the routes themselves stay, since 302 hits across 20 tracked tools depend on them, and only the front-end transport moves to the GraphQL auth roots); 5 `core/error error-contentType` and 6 `op-extra` rows → #297 and #289; the single `route-missing` row → #287; the two `RichText` deprecation rows in #230b need a seeded RichText row and a reachable reference.


## Batch Y gate verdict (round 3, tip c315292a, measured 2026-12-04T03:20:54Z)

Composition: five lane folds under one canonical gate - deprecation-2 `38b626c7` (f9e74fee), meta-converge-2 `85eadf79` (5a3e2c60), relative-tz `525cc9c8` (be2f75b1), wf-mount `83fd4a87` (34efb8d4), rest-dispatch `b3a6bc99` (c315292a). Diff against the previous origin/main `0b55f5e4`:  200 files changed, 8735 insertions(+), 19 deletions(-).

Raw rc markers from `rust/parity/batch-y/gate-2026-12-04-round3/rc-markers.txt`: `FMT_RC=0`, `CLIPPY_RC=0`, `WASM_CLIPPY_RC[nudge-front-core --lib]=0`, `WASM_CLIPPY_RC[nudge-front-ui --lib]=0`, `WASM_CLIPPY_RC[nudge-front-app --bins]=0`, `HARNESS_RC=0`, `GATE_DONE`. Canonical harness tally: 11 `test result:` lines, 3391 passed, 0 failure markers, ENOSPC lines in the harness log: 0.

Only two Rust files move in this batch and both are `rust/crates/server/src/metadata/api/selection.rs` (+76 from the deprecation half, +94 from the ARG_DEFAULTS half). They coexist without a duplicate symbol; the two new pins are `a_union_member_publishes_its_deprecated_field_on_the_type_answer` and `every_argument_default_parses_and_agrees_with_its_declared_type`. The other 197 files are tooling and capture artifacts under `rust/parity/` and `rust/tools/`.

Environment events recorded rather than hidden. Rounds 1 and 2 of this batch went RED twice: `FMT_RC=1` (unformatted fold) and `CLIPPY_RC=101` (six `dead_code` reports on the record-row drag helpers, `rust/crates/front-app/src/records.rs:972/:976/:989/:1000/:1006/:1029`), which is why `90cabc50` holds that 268-line block out of main. A later round reached the harness leg and lost it to `rustc-LLVM ERROR: IO failure on output stream: No space left on device` with zero `test result:` lines at 6.1 GiB free. This round ran after only main's own regenerable host cache `rust/target/debug/incremental` (6,309,336 KiB) was removed, which moved the volume from 6,077,436 to 10,121,892 KiB free.

The Docker VM is unresponsive (socket ping http=000, curl rc=28), so `rust/tools/test-workspace.sh:97` blocked forever in `docker info` in the previous round. This run put a `docker` shim that exits 1 at the front of PATH, which selects the script's own supported fallback: host PostgreSQL on :5444 plus local redis. The harness therefore ran on isolated database `nudge_workspace_test_71218`, redis 6379 and metadata redis `redis://127.0.0.1:6380/15`, not on the shared parity container.

What batch Y does NOT prove. (1) No ledger number is published from this batch: the reference `twenty-ref` on :3001 is down (http=000, rc=7), so no two-sided `rust/tools/measure-batch-ledger.sh` run exists - the deprecation family (47 rows + 9 markers) is code-landed with a PORT-SIDE wire capture only (`rust/tools/wire-deprecation-capture.py`, `rust/parity/deprecation/port-live-2026-12-04.json`). (2) `feature/record-drag-2` `88a8c64d` stays held out: its branch merges main as `eafdb22e` but still carries the 268-line block main removed, and 339 lines of its contribution have 0 test attributes. (3) `feature/wf-stale-2` `d86afced` stays held out until `workflow/recovery.rs` carries flip-proven pins. (4) #221 record-row drag has no live `/objects` pair. A green gate here proves the tree builds and its tests pass, not that any parity row closed.

## Batch Z gate verdict (15d8b978) (2026-12-04)

- Components folded onto 375821ff: 15d8b978 (Fold -> feature/meta-converge-2) / 53e32e31 (Fold -> feature/record-drag-2) / dd46205c (Fold -> feature/wf-stale-2).
- `cargo fmt --all --check` rc **0**; host `cargo clippy -j 2 --workspace --all-targets -- -D warnings` rc **0** with **1** `Checking nudge-server` line, so the leg measured this tree instead of replaying the warm cache.
- wasm32 front-plane clippy legs (`-D warnings`, the workspace leg strips `#[cfg(target_arch = "wasm32")]`): `nudge-front-core --lib` **0**, `nudge-front-ui --lib` **0**, `nudge-front-app --bins` **0**.
- `bash rust/tools/test-workspace.sh` rc **0**: **11** `test result:` lines, **passed=3432 failed=0**, 234 db_test lines, no `No space left on device`.
- Harness disk precheck: `free_kib=15723440`.
- Post-fold audit: the three folds touched only their own files; `front-app/src/records.rs` stayed blob-identical to 375821ff (the row-drag helpers live in `record_index.rs`), and each lane literal (`fn union_member_types`, `fn index_universal_identifier`, `fn build_search_vector_gin_index`, the sweep pin, the drag-seam pin) appears exactly once in the merged tree.
- `query/entry/graphql.rs` still carries **1** `"possibleTypes" => Value::Null` arm while `metadata/api/selection.rs` carries **1** `fn union_member_types`: #304a (the producer) is in this batch, #304b (the resolver arm that calls it) is dispatched to the `query/entry/graphql.rs` owner on this tip and is NOT claimed closed here.
- No ledger number is published from batch Z: `sh rust/tools/measure-batch-ledger.sh` stays blocked while `http://127.0.0.1:3001` answers `http=000 rc=7`, so #230a/#230b/#283/#297/#221/#216(c)/#216(d) remain open two-sided legs, not regressions.

## Step-type dispatch census re-measured on the batch AA tip (2026-12-04, 12b29ff3)

The Batch T verdict above records 17 of 23 names with a dispatch arm and hands `CREATE_CALENDAR_EVENT`, `CLASSIFY`, `AI_AGENT` onward as open work. That claim is superseded by measurement on this tip: the dispatch match opens at `rust/crates/server/src/workflow/actions/live.rs:1024` and its arm block (`:1025`-`:1051`) carries **22** distinct `WorkflowActionType::*` variants, including all three of those names (`run_create_calendar_event`, `run_classify`, `run_ai_agent`). The single name in `WORKFLOW_ACTION_TYPE_NAMES` (`rust/crates/server/src/workflow/actions/settings.rs:27`, 23 entries) without its own arm is `MCP_TOOL`, which reaches the fall-through at `rust/crates/server/src/workflow/actions/live.rs:1052` and answers `MCP_TOOL` plus the unavailable-action suffix — the refusal the reference gives for a disabled driver, asserted at `rust/crates/server/src/workflow/actions/live.rs:1606`. So the 23-type dispatch item is closed as arm-or-pinned-refusal; what remains open under #159 is MCP tool *execution* semantics, not dispatch coverage. Note `live.rs:120` is a different `match kind` (it computes `requested`), not the dispatch block.

Batch AA component 1 folded: `feature/core-introspection` -> `12b29ff3` (diff against `79ec2578`:  2 files changed, 934 insertions(+), 9 deletions(-); the Rust half is `rust/crates/server/src/query/entry/graphql.rs` +212/-9, closing #288 by naming the argument position of a non-integer `Int!` literal; artifact tracked at `NONE`). Nothing is pushed for batch AA until its single canonical gate is green. #304b stays open on this tip: `rust/crates/server/src/query/entry/graphql.rs:5639` is still `"possibleTypes" => Value::Null` while `metadata/api/selection.rs` carries the producer, and the lane that owns this file has the leg in flight.

## Batch AA ledger re-measure (2026-12-04, `e7ec2eb7`) — instrument output, no parity claimed

`sh rust/tools/measure-batch-ledger.sh` with `RUN_LABEL=2026-12-04-e7ec2eb7-seeded` completed green:
`BUILD_RC=0`, `GUARD=depinfo sources=315 newer_than_bin=0`, `BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`
(masked log tracked at `rust/parity/backend/measure-ledger-2026-12-04-e7ec2eb7.log`, 07:15:14Z-07:15:36Z).
Both halves are live: reference `/metadata` types=722 roots {Query 163, Mutation 309, Subscription 5};
reference core types=656; port core types=638; port `/metadata` ops 477/477 accepted. The
differ-fidelity selftest leg ran before the measure leg.

Headline: 138 -> **69** rows (129 -> 63 API divergences, 0 data-derived), 92 -> **53** groups,
measurement gaps 9 -> **6**. Per-kind deltas come from the two artifacts' own `totals.byKind`
(`api-surface-diff-2026-12-03-dcaf4d79-seeded.json` vs `api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`),
not from an estimate:

| kind | before | after | delta | what moved |
| --- | --- | --- | --- | --- |
| field-deprecated | 28 | 0 | -28 | batch Y fold of `feature/deprecation-2` (`38b626c7`): the port's `/metadata` registry now carries the deprecation column, so the generated text changed from "the port half is its source registry, which carries no deprecation column" to "both halves introspected" |
| root-field-deprecated | 11 | 0 | -11 | same leg |
| input-field-deprecated | 7 | 0 | -7 | same leg |
| argument-deprecated | 1 | 0 | -1 | same leg |
| deprecation-unmeasurable | 9 | 4 | -5 | same leg; the 4 remaining markers name types no other leg files (#230b) |
| error-hasLocations | 17 | 6 | -11 | batch X #249 - `rust/crates/server/src/metadata/api/errors.rs:189` now attaches locations to some /metadata errors; **6 rows still open** |
| framing | 12 | 3 | -9 | the `routes/**` framing block (#281) landed via batch Y/Z; 3 rows remain (header-set 1, empty-body-acceptance 2) |
| error-contentType | 8 | 7 | -1 | one core-plane leg now agrees; 7 remain (#297) |
| error-envelope | 0 | 2 | **+2** | the expired-token pair is now measurable on both sides and disagrees (`rust/crates/server/src/metadata/api/errors.rs:9`) - #185/#188/#219 stay open |
| route-missing | 1 | 3 | **+2** | the differ refuses to clear a `route-missing` row on any handler answer (#287): `/rest/dashboards/{}/duplicate`, `/rest/metadata/fields/{}`, `/rest/metadata/objects/{}` are back in the count, which is #251's last-segment identifier rule |
| route-extra | 37 | 37 | 0 | the `/auth` REST transport family (#296/#228) - the largest block still open |
| op-extra | 6 | 6 | 0 | port-only roots (#289, #230b) |
| introspection | 1 | 1 | 0 | #268/#283 |

Net: -52 (deprecation family) -11 (hasLocations) -9 (framing) -1 (contentType) +2 (envelope) +2 (route-missing) = **-69**.

Provenance correction to the batch Z verdict text above: "no ledger number is published from batch Z" was
blocked by `:3001` answering `http=000 rc=7`. The Docker VM is restored and the reference answers again, so
this run is a genuine two-sided measurement. A second blocker was mine, not the repo's: `/tmp` cleanup had
deleted `/tmp/nudge-parity-creds.json` and `/tmp/nudge-ref-creds.json`, which is what produced the earlier
`SEED_RC=1` / `MEASURE_RC=1` pair; both files were rebuilt from surviving per-lane credential copies and
validated by minting (port token resolves workspace `225e7928-607e-438c-b6c2-950a7b675206`, reference mint
returns 1 workspace) before this re-run.

Largest remaining block, measured: **37 `route-extra` rows** - the port registers 37 `/auth/**` REST paths the
reference cannot route (`rust/crates/server/src/auth/routes.rs:21`-`:31`,
`rust/crates/server/src/auth/account_tokens.rs:79`-`:95`, `rust/crates/server/src/auth/two_factor.rs:1845`-`:1853`,
`rust/crates/server/src/auth/workspace_lifecycle.rs:1575`-`:1579`, `rust/crates/server/src/auth/sso.rs:135`),
while upstream authenticates over GraphQL mutations and its auth controllers declare only GET redirects plus
SSO callbacks under `/auth`. Second: **15 error rows** (7 contentType + 6 hasLocations + 2 envelope).

**Dispatch census for the 69 measured rows** (one exclusive owner per row family, so no two lanes edit the
same file; sessions run model `efficient`, each in its own worktree, none of them runs the canonical gate):

| rows | family | owner | state |
| --- | --- | --- | --- |
| 37 | `route-extra` on `/auth/**` (#296/#228) | `c63f9ed8-a2e7-58b5-aa44-1d75ce0f9cf0`, `.worktrees/auth-transport`, branch `feature/auth-transport-2` | running |
| 4 | `deprecation-unmeasurable` = the type-absent `RichTextBody` / `IndexFilter` / `RichText` / `RichTextFilterInput` (#310) | metadata half `9162a9af-e1bd-5528-abb8-df5b61a2a8ff`; core half held for `83964a70-d53b-5136-a9bd-df25a137a99b` until #304b folds | running / held |
| 7 + 6 + 1 | `error-contentType` (all 7 at `rust/crates/server/src/metadata/api.rs:991`), `error-hasLocations` (all 6 at `rust/crates/server/src/metadata/api/errors.rs:189`), `introspection` (#297/#249/#268/#283) | `9162a9af-e1bd-5528-abb8-df5b61a2a8ff` (sole owner of `metadata/**`) | queued behind #310 |
| 5 | metadata-side `op-extra` roots (#297) | same lane | queued third |
| 3 | `route-missing` `/rest/dashboards/{}/duplicate`, `/rest/metadata/fields/{}`, `/rest/metadata/objects/{}` (#251) | `898706f6-ceb8-5a31-a03c-de881e17222d`, fresh branch `feature/rest-dispatch-2` | running |
| 2 | `error-envelope` expired-token pair (#185/#188/#219) | coordinator - the instrument, not a lane | `540d9f37` landed the reference-token chronicle; the case is decidable on the run after the next one, because a reference access token must age ~30 min before the reference side can answer the expiry branch. `EXPIRED_PROOF` now states `referenceTokenSource` so an aged-entry run cannot be confused with a fresh-token gap |
| 3 + 1 | `framing` (`GET`/`POST /graphql`, `POST /metadata`) and core-side `op-extra:abortFileUpload` (#289) | `83964a70-d53b-5136-a9bd-df25a137a99b` (`query/entry/graphql.rs`) | held until #304b commits and folds |

Nothing above is a parity claim: each family closes when its owner's re-measure shows the row gone with a
two-sided capture under `rust/parity/`, and the batch AA gate runs once, after every fold.


## UI parity lane — the frontend tier's first two-sided rows (2026-12-04, lane `feature/ui-parity`, tip `368ac973`)

Branch `feature/ui-parity`, worktree `.worktrees/ui-parity`. The #202 fold (`84795eee`) is on
`origin/main`; this section's rows are measured on the lane tip. Every capture below is two-sided
(reference `:3001`, read-only, and the port's own bundle served on `:3043` from the shared parity
database) and lives under `rust/parity/ui-parity-2026-12-04/`.

### #202 — the record-index Filter CTA is a floating popover (CLOSED, parity)

The reference opens the Filter button as a **floating dropdown**; the port rendered an inline
filter bar above the toolbar. Measured on both sides (`filter-cta-{reference,port}.json`,
`filter-cta-port-before.json`):

| surface | reference | port (before) | port (after) |
|---|---|---|---|
| popup | none — an inline bar that pushed the toolbar down 137px | inline bar | `x 996.86, y 87.5, w 322`, bottom-end, 8px below the trigger |
| trigger rect | `1270.09 / 55.5 / 48.77 / 24` | same rect, moved to `y 192.5` when open | same rect, unmoved |
| surface | `color(display-p3 1 1 1 / 0.5)`, radius 16, `color(display-p3 0 0 0 / 0.161) 2px 4px 16px` + `color(display-p3 0 0 0 / 0.078) 0 2px 4px`, `blur(12px) saturate(2) contrast(0.5) brightness(1.3)` | n/a | identical |
| open animation | none (no transition on the panel) | n/a | none (`transition: none`) |
| close icon | `tabler-icon-x` 14×14, stroke `color(display-p3 0.6 0.6 0.6)`, stroke-width **2px** | n/a | identical |
| focus on open | the search field | the trigger button | the search field |

Pins: `the_filter_panel_renders_the_reference_header`,
`the_filter_panel_autofocuses_the_search_field`, `the_filter_cta_css_carries_the_reference_geometry`,
`the_filter_cta_css_does_not_fade_the_panel`, `the_filter_cta_capture_matches_the_reference`,
`the_sort_popup_autofocuses_its_search_field` — flip-proven by
`rust/parity/ui-parity-2026-12-04/flip-filter-cta.sh` (F1–F5, each `rc 101` against a different
pin, each restore `rc 0` and byte-identical).

### #209/#210 — the four unmeasured cell types (CLOSED, parity for every family)

The port's dispatch was measured, not assumed: `front-core/src/record_fields.rs:475` (RATING) and
`:482-487` (`"NUMERIC" | "POSITION" | "TS_VECTOR"`), rendering through
`front-app/src/record_index.rs:1688` (`record_table_rating`). The reference's own source
(upstream 2.61.0 `FieldDisplay.tsx`) has **no branch** for NUMERIC, POSITION or TS_VECTOR (they
render `null`, i.e. the empty cell) and renders RATING as `RatingFieldDisplay` → `RatingInput`
(`role="slider"`, `aria-valuemin 1`, `aria-valuemax 5`, `aria-valuenow` = the filled count, five
`IconTwentyStarFilled` at 16px).

Two-sided census of the live workspaces (`cell-type-census-{reference,port}-2026-12-04.txt`,
read-only `/metadata`):

| type | reference | port |
|---|---|---|
| NUMERIC | 4 fields, **0 non-system** (`agentChatThread.total*Credits`) | 0 fields |
| RATING | 0 fields | 0 fields |
| POSITION | 7 fields, **0 non-system** (`*.position`) | 7 fields, **0 non-system** |
| TS_VECTOR | 7 fields, **0 non-system** (`*.searchVector`) | 7 fields, **0 non-system** |

A system field never reaches a record-table cell, so **the reference renders no cell of any of
the four types**, and the port renders none either. The live grids agree
(`cell-types-{reference,port}.json`): the reference's people grid has 11 cells / 9 empty / **0**
`role="slider"` cells; the port's has 15 / 12 / **0**. The port's renderer output for the four
types is dumped and byte-stable (`cell-renderer-port-dump-2026-12-04.txt`): RATING → the 5-star
slider, the other three → the empty cell — which is what the reference's contract says it would
render.

Per-family pins, one per type, flip-proven by `rust/parity/ui-parity-2026-12-04/flip-cell-types.sh`
(C1–C4, each `rc 101` against a different pin, each restore `rc 0` and byte-identical):
`a_rating_cell_renders_the_reference_star_slider`,
`a_numeric_cell_renders_the_reference_empty_display`,
`a_position_cell_renders_the_reference_empty_display`,
`a_ts_vector_cell_renders_the_reference_empty_display`.

**Ceiling:** a live two-sided DOM of a *rendered* cell of these types cannot exist while both
workspaces hold zero non-system fields of them; the reference side of the contract is upstream
source plus the census above.

### #216(c) — the add-column popover does not rove focus (OPEN, port side)

Measured on both sides (`216-focus-side-panel-{reference,port}.json`):

| step | reference | port |
|---|---|---|
| focus after the popover opens | `input` "Search fields" | `input` "Search fields" |
| focus after `ArrowDown` | a **list item** (`button`, `tabindex="0"`) | **still the search input** |
| list item `tabindex` tally | `tabindex=0`: 1, `tabindex=-1`: 16 (roving) | `tabindex=0`: 0, `tabindex=-1`: 0 |

Port side to change: `rust/crates/front-app/src/record_index.rs:1792` (`add_column_picker`) and
`:1771` (`add_column_option`) — the option buttons carry no `tabindex` and nothing moves the
active option on `ArrowDown`/`ArrowUp`. The popover primitive traps `Tab` but has no roving list
(`rust/crates/front-ui/src/components/popover.rs:442` `focus_first`,
`rust/crates/front-ui/src/components/overlay_support.rs:149` `trap_focus`).

### #216(d) — the side panel opens as a ROUTE, not as a `?panel=` overlay (OPEN, not this lane's file)

Measured on both sides (same artifacts):

| property | reference | port |
|---|---|---|
| URL after opening a record | `/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…` — the list route is preserved and the record rides in a `?panel=` query param | `/objects/people/bc41a498-…` — the list route is **replaced** by the record route |
| panel box | `x 1040, y 0, w 400, h 900` | `x 1040, y 0, w 400, h 900` (identical) |
| panel position | `static` on the wrapper | `fixed`, `inset 0px 0px 0px 1040px`, `z-index 21` |

The geometry already matches; the **mode** does not. `rust/parity/app-behavior-2/side-panel/side-panel-light-summary.txt`
recorded the same asymmetry on 2026-12-03.

The file is `rust/crates/front-app/src/side_panel.rs`, which is **not** this lane's, so the change
is specified here for the coordinator to route:

| site | today | the reference's shape |
|---|---|---|
| `side_panel.rs:185` — `fn route(&self) -> String { format!("/objects/{}/{}", self.plural, self.id) }` | the record route, used as the panel's destination | keep the list route and carry the record in `?panel=<url-encoded record route>` |
| `side_panel.rs:977` — `class="record-side-panel-shell routed-record-side-panel-shell"` | the routed-mode marker is always applied | the overlay mode needs its own class and must not set the routed marker |
| `side_panel.rs:919` / `:928` — the two `navigate(entry.route())` calls | navigating to the record route | navigate to the list route with the `?panel=` parameter, so the list stays mounted behind the panel |

The reference's exact parameter shape, measured live: `?panel=%2Fobject%2Fperson%2F<record-uuid>`
(the URL-encoded `/object/<singular>/<id>`), and the panel closes back to `/objects/people`.

### The empty grid keeps its column header row (UI parity lane, 2026-12-04, lane tip `368ac973`)

Captured two-sided on `/objects/opportunities` (the one grid that is empty on both sides)
— `rust/parity/ui-parity-2026-12-04/empty-state-{reference,port}-empty-2026-12-04.json` + the
matching PNGs:

| | reference | port (before) | port (after) |
|---|---|---|---|
| illustration (`parallax`) | the "no record" parallax plate | identical | identical |
| title | `Add your first Opportunity` | identical | identical |
| subtitle | `Use our API or add your first Opportunity manually` | identical | identical |
| action | `+ Add a Opportunity` | identical | identical |
| column header row | **present** (checkbox, Name, Amount, Created by, Close date, Company, Point of Contact, `+`) | **absent** | present when the view's columns are known |

The port's empty branch replaced the whole table instead of keeping the header row above the empty
state (`rust/crates/front-app/src/record_index.rs`, the `<Show>` fallback of the grid). It now
renders the head for the table view, the same way the loading branch does. Pin
`the_empty_grid_keeps_the_column_header_row`, flip-proven by
`rust/parity/ui-parity-2026-12-04/flip-empty-states.sh` (E1 `rc 101` against that pin, restore
`rc 0`, byte-identical).

**Ceiling on the live proof:** the port's parity workspace `225e7928` was seeded **before**
`opportunity` was added to the standard objects, so the port's `/metadata` publishes 10 objects
without `opportunity` (`rust/crates/server/src/standard_objects.rs:234` declares it with the same
six fields the reference publishes: name, amount, createdBy, closeDate, company, pointOfContact;
`seed_standard_objects` runs at workspace creation — `rust/crates/server/src/auth/service.rs:285`).
The port's opportunities grid therefore has no columns to render. **Not this lane's file** — the
fix is to re-seed the parity workspace (or backfill the missing object); until then the port leg
of this row is a CSS/DOM contract, not a live pixel pair.

### Keyboard shortcut map (UI parity lane, 2026-12-04) — two-sided, two gaps

`hotkey-map-{reference,port}.json` (one session per side, the same key sequence):

| key | reference | port | verdict |
|---|---|---|---|
| `mod+k` | the command menu opens, focus moves into its search input | the command menu opens, focus moves into `command-menu-input` | MATCH |
| `f` | nothing | nothing | MATCH (the filter CTA has no shortcut on either side) |
| `shift+/` | opens the **Keyboard shortcuts** dialog (`role="dialog"`, "Keyboard shortcuts" + a shortcut table) | **nothing** | OPEN — the port has no shortcut-help surface |
| `ArrowDown` | moves a *visual* row focus; `document.activeElement` stays `BODY` | moves DOM focus onto the row (`record-table-row`) | OPEN — the row-focus model differs |
| `Enter` on a focused row | nothing (the reference opens a record on click) | opens the side panel **as a route** (`/objects/people/<id>`) | OPEN — the same root cause as #216(d) |
| `Tab` trail | `a._chip_i928o_1` → `div` → `div` → `div` | `body` → `div.t-popover-trigger` → `button.drawer-header-button` → `button.drawer-header-button` | OPEN — different tab order and stop count |

The `shift+/` shortcut-help dialog is a **feature gap**, not a defect: the port has no
shortcut-help surface at all. Upstream it is the keyboard-shortcuts dialog; the port's
`rust/crates/front-app/src/hotkeys.rs` is a parser (`HotkeySpec::parse`) with no help surface, so
the gap is the absence of a dialog component rather than a wrong binding.

### #221 — the record-row drag: the port is wired, the drag IMAGE now matches, the reorder leg is unobservable on the reference (UI parity lane, 2026-12-04, lane tip `849529cb` + the drag commit)

**Premise correction.** The port's record-row drag is **not** an unwired slice. The cut at
`4255a549` removed the old position helpers from `rust/crates/front-app/src/record_order.rs`
(`RecordPosition`, `record_positions`, `row_destination_index`,
`compute_new_position_of_dragged_record`, `compute_dropped_record_position`); the tree now
carries a **live** implementation in `rust/crates/front-app/src/record_index.rs` —
`record_row_drag_enabled` (`:1096`), `record_row_positions` (`:1100`), `dropped_record_position`
(`:1113`), `record_row_drop` (`:1130`), `reorder_records` (`:1153`), the pointer wiring
`install_row_drag_listeners` (`:1253`) and the commit handler (`:3825`) that reorders the rows
optimistically and then writes the new fractional `position` to the server
(`update_record(&token, &object, &dragged_id, {"position": …})`).

**The pins at `rust/crates/front-app/src/records.rs:2012` / `:2024` / `:2032` / `:2046` are NOT
row-drag pins.** They pin the **column** drag: `column_drag_destination` (`:925`) and
`dragged_view_field_position` (`:933`) — the view-field arithmetic. They pin no live record-row
behaviour, so they cannot close #221.

**Two-sided measurement** (`rust/parity/ui-parity-2026-12-04/row-drag-{reference,port}.json`,
`row-drag-port-companies.json`, `row-counts-{reference,port}.json`, plus the PNGs), reference
`/objects/probes` and port `/objects/companies`, same key/pointer sequence
(idle → pointerdown → dragging → after-drop):

| leg | reference | port (before) | port (after) |
|---|---|---|---|
| the drag image | a **clone row** (`table-row` + the row's classes, `pointer-events: none`, opacity 1, the handle cell marked `data-dragging="true"`) follows the pointer | the **original row** was translated with the pointer (`transform: translateY(…)`), no clone | a clone row (`record-table-row-clone`, `pointer-events: none`, opacity 1, the handle marked `data-dragging="true"`) follows the pointer |
| the dragged source | stays in place, **opacity 0.3** | followed the pointer at opacity 0.6 (the column-drag feedback token) | stays in place at **opacity 0.3** (`--dnd-drag-source-opacity`) |
| the drop seam | the element below the dragged row moves down **8px** (the seam gap opens) | no gap | the rows at/after the seam move down **8px** (`ROW_DRAG_SEAM_GAP`) |
| the drop commit | not observable (see the ceiling) | the reorder + the `position` write are implemented; with an active sort the commit is refused by `record_row_drag_enabled` | unchanged |

Pin `a_dragged_row_leaves_a_dimmed_source_and_a_following_clone`
(`rust/crates/front-app/src/record_index.rs`), flip-proven by
`rust/parity/ui-parity-2026-12-04/flip-row-drag.sh` (D1 the clone rendered as a plain row, D2 the
source not dimmed, D3 the seam gap closed — each `rc 101` against the pin, each restore `rc 0`
and byte-identical).

**Ceiling on the reorder + persistence legs (L3/L7):** no grid on either side renders more than
one row, so no drag can move a row on either side. The reference's grids
(`row-counts-reference.json`): people **1**, probes **1** (its "All Probes · 1" view shows one
record of 123), messages / attachments / calendarEvents / workflowRuns / timelineActivities **0**.
The port's grids (`row-counts-port.json`): people **1**, companies **2**, messages /
messageThreads / messageLists **0**. A same-fixture two-row drag pair therefore needs a
reference view with at least two rendered rows — closing #221 needs that fixture, then the same
capture script re-run on both sides.

# The `/rest/ai` REST contract, and the dashboard-duplication capability (2026-12-04, branch `feature/rest-dispatch-2`, base `7d2bcd69`)

Authored outside the `GENERATED api-surface-diff` markers on purpose: the first block is a premise
correction about what the differ can see, the second is a capability gap the differ cannot see at all.
Neither is a parity claim for the other lanes' files.

## The briefed `route-missing` row for `/rest/ai` does not exist on the published tree

Measured on `7d2bcd69` inside the markers (`:6601`/`:6697`, measure label
`2026-12-04-4d95c361-seeded`, header `Rows: **89** … **49 groups**`): `route-missing` table rows = **0**,
and no line between the markers names `/rest/ai`. The sentence quoted from the ledger - *"the AI
generate-text surface is a tracked todo cluster"* - is the tuple `("/rest/ai/", …)` in
`REST_TODO_GROUPS` (`rust/tools/api-surface-diff.py:6616-6617`), which `rest_group_note` (`:6634`) returns
as a `known=` annotation at `:5697`, `:5720` and `:5756`. It labels rows, it does not create one.

Two instrument facts decide what can be closed here:

- the route-missing leg probes **GET only** (`:5702-5703`), and on `GET /rest/ai/generate-text` the
  reference itself falls through to the record dispatcher - so the leg compares two dispatcher answers,
  never the AI route.
- `dispatch_clear_verdict` (`:5551`) is what makes a dispatcher refusal *look* like parity, and the
  docstring at `:5555-5557` names this exact path as the case the #287 rule was written against.

So the AI surface had no row to close; it had an unscored POST. The port was still wrong there, and the
only honest deliverable is the measured contract plus a mount that reproduces it.

## What the reference's AI controller answers, measured read-only

Capture `rust/parity/rest-dispatch-2/ai-294-2026-12-04/reference-probes.json` (GET plus POST/PUT/DELETE
whose bodies are invalid by construction; `writesIssued` states that no AI input field is present, so no
generation handler is reached). The credential is minted with the ledger's own tool and decodes to
`type=ACCESS` with `userId` / `userWorkspaceId` / `workspaceMemberId`, i.e. a **user session**, so the
403 below comes from the permission-flag check and not from principal classification.

| request (reference `:3001`, workspace `Host:`) | status | body |
| --- | --- | --- |
| `POST /rest/ai/generate-text` with `{`, `{"garbage":1}`, `[]`, and the same with `Content-Type: application/json` | 403 | 131 B `{"statusCode":403,"error":"Error","messages":["Entity performing the request does not have permission"],"code":"PERMISSION_DENIED"}`, `application/json; charset=utf-8` |
| `POST` / `GET` without a credential | 403 | 92 B `{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}`, bare `application/json`, chunked |
| `GET` / `PUT` / `DELETE /rest/ai/generate-text` | 400 | 99 B dispatcher refusal `"'generate-text' is not a valid UUID"` |
| `GET /rest/ai` | 400 | 100 B dispatcher refusal `"object 'ai' not found. eg: companies"` |

The denial is decided upstream at `engine/metadata-modules/ai/ai-generate-text/controllers/ai-generate-text.controller.ts:42-59`
(`@Controller(`${ApiPath.Rest}/ai`)` + `AccessPolicyGuard({authPrincipals: {userSession: {standard,
impersonated, playground, workspaceAgnostic: false}, apiKey: true, oauthClient: true, application: true},
requiredPermissionFlags: [PermissionFlagType.AI]})`), then `engine/guards/access-policy/access-policy.service.ts:72-78`
throws `buildPermissionFlagDeniedException()` - `PermissionsException` with
`PermissionsExceptionCode.PERMISSION_DENIED` whose message literal is `engine/permissions/permissions.exception.ts:195`.
`@Post('generate-text')` is the only handler on the controller (`:76`), so the surface is POST-only and the
GET/PUT/DELETE legs above are the dispatcher, not the AI route.

## What landed on the port

`rust/crates/server/src/routes/rest_app/ai_generate_text.rs` (new, in this lane's owned directory) registers
`POST /rest/ai/generate-text` and answers the 131-byte frame when the caller's resolved permission flags do
not include `AI`, reading the same `permissionFlags` list the port already exposes to `metadata/**`
(`permissions/settings.rs:264-284`, the idiom mirrored from `metadata/api/validation_rules.rs:230-234`).
Mount: `rust/crates/server/src/routes/rest_app/mod.rs:68-71`. Everything that is not that exact
method-and-path pair is handed to `rest_plane`, so the dispatcher legs (99 B / 100 B) stay the dispatcher's
answer instead of becoming a manufactured agreement.

## What stays open, and why

| leg | state | reason |
| --- | --- | --- |
| AI flag granted → the generation itself | OPEN, not this lane | the port has no AI REST runtime; `ai/**` is the ai lane's area. With the flag granted this mount falls through to the dispatcher, which is what happens today on every path. The reference would instead reach `ai-generate-text.controller.ts:87-91` and answer 503 `API_KEY_NOT_CONFIGURED` through `engine/metadata-modules/ai/filters/ai-api-exception.filter.ts` - a body no read-only probe can produce, because it needs a role carrying the AI flag and the ledger credential is the only mintable one |
| `Deprecation` header (`@Header` at `:77`, value from `ai-generate-text-deprecation-header-value.constant.ts`) | UNMEASURABLE | the guard denies before the handler, and the captured header names on every denied leg contain no `deprecation`; it can only be observed on a response the read-only rule forbids producing |
| `apiKey` / `oauthClient` / `application` principals (`apiKey: true, oauthClient: true, application: true` at `:53-55`) | OPEN | principal classification throws `AuthPrincipalRefusedException` (`access-policy.service.ts:50`) for a `workspaceAgnostic` session - a frame this lane has not measured, and minting those principals needs a write to the reference, which the standing rule now forbids |
| differ coverage of this POST | OPEN, deliberate | a blanket POST probe over the reference-declared route set is not admissible: an empty-body `POST /rest/companies` **created a row** on a port instance and is the same shape the reference accepts on record routes (see `rust/parity/rest-dispatch-2/framing-281-2026-12-04/README.md`, "Incident"). Only a per-path, rejected-by-construction leg is safe, and that is a separate instrument task |

## CAPABILITY residual: duplicating a dashboard does not exist in the port

This is the row DECISION 1 asked to keep as a capability gap rather than close with a stub route. The port
has **no dashboard duplication**: registering `POST /rest/dashboards/{id}/duplicate` to only refuse would
clear a ledger line without the feature, which is the failure mode the whole batch is trying to stop.

| axis | reference | port |
| --- | --- | --- |
| route | `modules/dashboard/controllers/dashboard.controller.ts:16` (`@Controller(`${ApiPath.Rest}/dashboards`)`) + `:32` (`@Post(':id/duplicate')`) | no REST mount; the path falls to the record dispatcher, which answers 400 `Cannot POST /rest/dashboards/{…}/duplicate` (`query/entry/rest.rs`) |
| capability | `modules/dashboard/services/dashboard-duplication.service.ts:53` `duplicateDashboard()` - reads only `id,title,pageLayoutId,position` (`:28-33`), refuses when the source has no layout (`:81-89`), requires record-create permission on `dashboard` (`:95-106`), copies the page layout (`:109-114`), inserts the copy titled `appendCopySuffix(title)` at the same `position` (`:187-196`), and **destroys the orphaned layout if the insert fails** (`:164-175`) | nothing implements any of those steps |
| return | `modules/dashboard/dtos/duplicated-dashboard.dto.ts`: `id`, `title`, `pageLayoutId`, `position`, `createdAt`, `updatedAt` | only a declaration exists: `StubRoot { name: "duplicateDashboard", kind: Mutation, return_type: "DuplicatedDashboard!" }` at `rust/crates/server/src/metadata/api/service.rs:13347-13351`, plus selection references at `metadata/api/selection.rs:4360/:4954/:6473` - a schema stub, no resolver |
| why no ledger row scores it | the differ probes the templated path with the null UUID and GET only, so both sides answer the dispatcher's 228-byte refusal and the pair clears on shape | the same absence reads as agreement, which is exactly why it is recorded here instead |
| success body | unmeasurable on this deployment: the reference workspace's `dashboard` table is empty, so no source row exists to duplicate | n/a |
| who should take it | the coordinator - the work spans `modules/dashboard/**` equivalents (record insert + page-layout copy + rollback), i.e. a runner feature, not a route | - |

## Auth roots on the metadata plane: wired, wireable, and blocked on visibility (2026-12-04)

The 35 `route-extra` rows are the port's REST `/auth/**` routes (`auth/routes.rs:21-31`,
`auth/account_tokens.rs:58-87`, `auth/two_factor.rs:1845-1853`, `auth/workspace_lifecycle.rs:1577-1581`,
`auth/sso.rs:135`). They cannot be deleted while the matching GraphQL root is a `STUB_ROOTS` fallback,
because that would turn "reachable over the wrong transport" into "capability missing". This is the
per-root state as measured on `feature/meta-converge-2` at `714d71bf`.

The root names come from a read-only `__type` census of the reference on both planes, kept in
`rust/parity/auth-roots-2026-12-04/reference-metadata-all-roots.txt` and
`reference-core-all-roots.txt` (`enumerate-reference-roots.py`). Two premises corrected by that census:

- The reference declares these roots on the **metadata plane**. Of `renewToken`, `signUp`,
  `getAuthTokensFromSSOExchangeToken`, `createApiKey`, `generateApiKeyToken`, `revokeApiKey`,
  `apiKey`, `apiKeys`, `activateWorkspace`, `impersonate`, `stopImpersonation`,
  `emailPasswordResetLink`, `validatePasswordResetToken`, `updatePasswordViaResetToken`,
  `resendEmailVerificationToken`, `verifyEmailAndGetLoginToken`, `findWorkspaceInvitations` and the
  nine `getAuthTokensFromOTP`/`initiateOTPProvisioning`-style two-factor roots, **none is declared on
  `/graphql`** (`reference-core-all-roots.txt` answers 0 for every one of them). An earlier reading of
  this block said the reference declares none of them; that came from a stale schema artifact, not the
  live reference.
- The port's two tables already declare **exactly** the 477 roots the reference declares
  (`root-table-census.py` → `REF_ONLY_MISSING_FROM_PORT=0`), 134 of them real and 348 as
  `STUB_ROOTS`. So no `route-extra` row can be closed by declaring a root; a row closes when the
  route is deleted **and** its root is real, which is why wiring and deletion are two edits in two
  lanes.

Already answered by a real resolver in `metadata/api/handlers.rs` (`dispatch_public`, `:1412-1450`), so
their REST route is droppable today: `checkUserExists` (`:1926`), `getLoginTokenFromCredentials`,
`getAuthTokensFromLoginToken` (`:1766`), `signIn` (`:1637`), `signOut`, `currentUser` (which is what
`/auth/me` re-implements inline at `auth/routes.rs:313`), `getRoles` (which is what `/auth/roles`
re-implements through `api_keys::roles_json` at `auth/routes.rs:199`), `findWorkspaceFromInviteHash`,
`checkWorkspaceInviteHashIsValid` - covering `/auth/check-user`, `/auth/login-token`, `/auth/tokens`,
`/auth/sign-out`, `/auth/me`, `/auth/roles`.

`renewToken` became real on this branch: `ROOT_KINDS` carries it at
`metadata/api/operation_kind.rs:103`, the `STUB_ROOTS` entry is deleted, and the resolver calls the
already-public `auth/service.rs:517 renew_token`. `/auth/token` (`auth/routes.rs:25`) is therefore
droppable too.

Wireable with no grant, because the implementation is already `pub` in `auth/**` (the metadata plane
only calls it): `signUp` → `auth/service.rs:95`, `getAuthTokensFromSSOExchangeToken` →
`auth/sso/flow.rs:146`, `revokeApiKey` → `auth/api_keys.rs:272`, `generateApiKeyToken` →
`auth/api_keys.rs:166`, and the OTP family → `auth/two_factor.rs:638` (`initiate_provisioning`), `:769`
(`validate_strategy`), `:898` (`issue_backup_codes`), `:939` (`remaining_backup_code_count`), `:969`
(`delete_method`), `:1248` (`get_auth_tokens_from_otp`), `:1279` (`redeem_recovery_code`), `:1472`
(`generate_recovery_code_for_target`). All nine `/auth/otp/**` routes map to roots the reference
declares, and each of those roots is currently a `STUB_ROOTS` shape.

BLOCKED-ON-VISIBILITY - the implementation exists but every entry point is private, so the metadata
plane cannot reach it without editing `auth/**`, which the auth-transport lane owns this cycle. Each
row is the function that must become `pub`, not a missing feature:

| root | function that must be exposed | file:line | REST route it blocks |
| --- | --- | --- | --- |
| `emailPasswordResetLink` | `email_password_reset_link` | `auth/account_tokens.rs:851` | `/auth/email-password-reset-link` (`:63`) |
| `validatePasswordResetToken` | `validate_password_reset_token` | `auth/account_tokens.rs:941` | `/auth/validate-password-reset-token` (`:67`) |
| `updatePasswordViaResetToken` | `update_password_via_reset_token` | `auth/account_tokens.rs:974` | `/auth/update-password-via-reset-token` (`:71`) |
| `resendEmailVerificationToken` | `resend_email_verification_token` | `auth/account_tokens.rs:649` | `/auth/resend-email-verification-token` (`:59`) |
| `verifyEmailAndGetLoginToken` | `verify_email_login_token` | `auth/account_tokens.rs:532` | `/auth/verify-email` (`:58`) |
| `verifyEmailAndGetWorkspaceAgnosticToken` | `verify_email_login_token` | `auth/account_tokens.rs:532` | (same route) |
| `findWorkspaceInvitations` | `find_workspace_invitations` | `auth/account_tokens.rs:1528` | `/auth/workspace-invitations` (`:75`) |
| `resendWorkspaceInvitation` | `resend_workspace_invitation` | `auth/account_tokens.rs:1550` | `/auth/workspace-invitations/resend` (`:79`) |
| `deleteWorkspaceInvitation` | `delete_workspace_invitation` | `auth/account_tokens.rs:1598` | `/auth/workspace-invitations/delete` (`:83`) |
| (accept flow) | `accept_workspace_invitation` | `auth/account_tokens.rs:1623` | `/auth/workspace-invitations/accept` (`:87`) - no reference root of that name exists |
| `activateWorkspace` | `activate_workspace` | `auth/workspace_lifecycle.rs:1015` | `/auth/workspace/activate` (`:1578`) |
| `impersonate` | `impersonate` | `auth/workspace_lifecycle.rs:1238` | `/auth/impersonate` (`:1579`) |
| (impersonation token pair) | `impersonation_tokens` | `auth/workspace_lifecycle.rs:1378` | `/auth/impersonation/tokens` (`:1580`) - no reference root of that name exists |
| `stopImpersonation` | `stop_impersonation` | `auth/workspace_lifecycle.rs:1496` | `/auth/stop-impersonation` (`:1581`) |
| (workspace read) | `create_workspace` | `auth/workspace_lifecycle.rs:915` | `/auth/workspace` (`:1577`) - no reference root of that name exists |
| `createApiKey` | shape block, not visibility: `create_api_key` is `pub` but `ApiKeyRow` selects four columns | `auth/api_keys.rs:193`, `:38`, `:77` | `/auth/api-keys` (`auth/routes.rs:29`) |
| `apiKey` | `fetch_api_key` is private | `auth/api_keys.rs:71` | - |
| `apiKeys` | no list function exists (the module's only row queries are `fetch_api_key` and `validate_api_key_for_minting`) | `auth/api_keys.rs:71`, `:131` | - |

`account_tokens.rs` and `workspace_lifecycle.rs` declare `pub fn router()` and nothing else public
(`account_tokens.rs:56`, `workspace_lifecycle.rs:1575`): 56 and 42 private functions respectively. The
metadata plane can run its own SQL - `handlers.rs:1856` does exactly that inside
`find_workspace_from_invite_hash` - but a second copy of that SQL is how the two planes drift, so these
rows wait on the grant rather than on a rewrite.

Granted 2026-12-04 (coordinator relay to the auth-transport lane, not yet landed): `fetch_email_verification_token`
(`auth/account_tokens.rs:287`), `validate_email_verification_token` (`:303`), `verify_email_login_token`
(`:532`), `resend_email_verification_token` (`:649`), `email_password_reset_link` (`:851`),
`validate_password_reset_token` (`:941`), `update_password_via_reset_token` (`:974`),
`create_workspace_invitation` (`:1267`), `send_invitations` (`:1497`), `find_workspace_invitations`
(`:1528`), `resend_workspace_invitation` (`:1550`), `delete_workspace_invitation` (`:1598`),
`accept_workspace_invitation` (`:1623`), `activate_workspace` (`auth/workspace_lifecycle.rs:1015`),
`impersonate` (`:1238`) and the stop-impersonation fn after it become `pub(crate)` so the metadata plane
can call them. Until that commit is on this branch the rows above stay BLOCKED-ON-VISIBILITY, and this
lane does not edit `auth/**` to get ahead of it.

The three api-key roots are a shape block as well as a visibility block: the reference answers
`ApiKey! { id, name, expiresAt, revokedAt, createdAt, updatedAt, role: Role! }`
(`reference-root-shapes.txt`) while the port's `ApiKeyRow` selects four columns (`auth/api_keys.rs:42`)
and `api_key_json` answers those four (`:64`). Wiring them before the `role` join exists would publish
a shape the reference does not have, which is the drift this lane is meant to remove rather than add.

Three `/auth/**` routes have no metadata root on either plane in the reference at all
(`/auth/workspace`, `/auth/workspace-invitations/accept`, `/auth/impersonation/tokens`). Their behaviour
reaches the reference through other roots - an invitation is accepted by
`signUpInWorkspace(workspaceInviteHash, workspacePersonalInviteToken)`, an impersonation token pair by
`impersonate -> Impersonate! { loginToken, workspace }` - so those three rows need a decision about
where the capability belongs, not a grant and not a wire.

Probe note: `activateWorkspace(data: {displayName: "x"})` was removed from the two-sided battery
because the reference answered it with `data` instead of refusing it, so the case was a live mutation
rather than a by-construction refusal. The follow-up read-only `currentWorkspace` showed `displayName`
still `My Workspace` and `activationStatus` still `ACTIVE`, so nothing was renamed - but a probe that
depends on a mutation being idempotent is not a probe.




## Batch AC leg — chat-surface two-sided DOM pair (#201, twenty-six open rows and one blocked pair, port anchors verified)

## Batch AC leg — chat-surface two-sided DOM pair (#201, twenty-six open rows and one blocked pair, port anchors verified)
 c8ccc4c1

Artifacts and the full write-up: `rust/parity/chat-surface-2/NOTES.md` §§1–11 with
`rust/parity/chat-surface-2/artifacts/**` (reference half under `<theme>-<label>`, port half under
`port-<theme>-<label>`, the per-surface pair under `pairs/`; 934 tracked files / 50,520 KB / 32 dirs,
`NOTES.md` §8.1), one instrument
`capture-ai-ref.mjs` (`side=reference|port`) driven by `ref-run.sh` / `port-run.sh`, then compared by
`diff-sides.py`, `geometry.py`, `icon-census.py`, `pixel-diff.sh`, and paired surface-by-surface by
`pair-diff.sh` → `pair-index.py` → `pair-classify.py`. The end-to-end command per half is
`NOTES.md` §0.1; every leg's verdict is read from an rc marker echoed into its log, never from the
wrapper's exit code. This appends **below** the
`<!-- END GENERATED api-surface-diff -->` marker (`:6811` on this tip, and the file has exactly the two
marker lines so the guard can locate them), so the next differ run cannot clobber it.

The pair run (`NOTES.md` §10) measures 14 legs — seven surfaces × two themes — through the repo's own
`compare-chat-dom.py` and `compare-objects-plane-pixels.py`: **294 deltas, of which 84 are the one CSS
rule in #201-x, 8 are capture-phase animation rects, 10 are parked off-screen anchors, and all 192
remaining structural deltas are in the two `/agents` legs (#201-y)**. On the six surfaces the reference
actually renders, the differ's node counts agree exactly (134/134, 32/32) and no structural delta
survives that accounting, on either theme — a measurement result over those legs, not a parity claim
about the states neither half could reach. The AI-settings plane was paired separately with the root
substitution row #201-e forces (`NOTES.md` §10.1): **10,735 deltas over 12 legs and 5.76–9.93 %
differing pixels, with no single-rule collapse** (#201-aa).

Nothing here is a parity claim: every row is an OPEN difference or an explicitly uncapturable leg, and
the three run states (queued / running / finished) were not observable on **either** half.

| row | measured difference (ref → port) | port anchor | status |
| --- | --- | --- | --- |
| #201-a | 10 chat controls carry `transition: background / 0.1s / ease` on the reference, `all / 0s` on the port (5 composer controls, 3 prompt chips, header home, header command-menu) — theme-invariant: the same 16 controls resolve on both halves in each theme, 7 agree and the other 9 differ with identical light/dark values | `assets/chat.css` declares exactly one transition, the ring's `stroke-dashoffset` at `:462`; `.app-icon-button` has a `:hover` background and no transition at `style.css:230-241`; the tenth member measured in the single-target `menu` leg, `NOTES.md` §9.5 | OPEN |
| #201-b | tier bars: reference marks the 2 darker bars active, the port marks the 3 lighter ones (same 5 bars, 3.2×8, x 1124.5→1145.2) | `pages/chat.rs:211-221` (`chat-tier-bar--active`) | OPEN |
| #201-c | drawer rail rows `[8,96,32×32]` / `[8,130,32×32]` with radius 8px vs port `[8,48,32×28]` / `[8,78,32×28]` with radius 4px | `assets/drawer-tabs.css:14-24` (`height: var(--t-spacing-7)`, `border-radius: var(--t-border-radius-sm-round)`) | OPEN |
| #201-d | composer editor computed `cursor: text` → `auto` | `assets/chat.css:395-402` styles `.tiptap` with no cursor | OPEN |
| #201-e | `/settings/ai/**` carries no surface marker at all, so the DOM projection has nothing to scope to (the chat page does emit one) | `src/settings.rs:357` `div.settings-page`, `:400` `section.settings-content`; `grep -c data-page-surface src/settings.rs` = 0 | OPEN |
| #201-f | active settings tab is `data-active="true"` on the reference; the port has 0 such attributes and uses a class | `src/settings.rs:2233`, `:2417`, `:3089`; styled at `assets/settings-leaf.css:281` | OPEN |
| #201-g | tab widths 66/82/69/69/76 × 40 at y 48 vs port 29.8/45.7/32.5/33.5/39.7 × 34 at y 50.5 at the same 13px/500 | `assets/settings-leaf.css:269` `.settings-tab` | OPEN |
| #201-h | addressing inversion: the reference deep-links tabs by **hash** and answers the path form with its 404 surface (1137 nodes); the port registers the path form and renders an identical panel for all five paths (591/489 each, 128 identical text lines) | `src/settings.rs:2788` `AI_TABS`, `:2749` `leaf_tab_index`, `:3356` `AiSettings` (0 route reads in `:3356`–`:3560`) | OPEN, decide one form |
| #201-i | wire: the reference requests `GetAiChatUsage` and `GetAgentChatOpenThreadsSummary` on `/chat`, the port requests neither, so the thread list and the usage ring have no data path | 0 hits for both operation names across `front-app/src` + `front-core/src`; the only `AddQueryToEventStream` in the tier is `front-core/src/sse.rs:254`, `:262` | OPEN |
| #201-j | the composer's disabled state is not a state: `Send message` and `Fast` cannot change after any input path (three tried, `flipsFromBefore=0`) | `pages/chat.rs:295`/`:301` (tier) and `:313`/`:320` (send) write `data-disabled`/`disabled` as literals; 0 `create_signal` and 0 `on:` handlers in the 753-line file; pins at `:699-700` assert the disabled shape | OPEN |
| #201-k | no run-queueing UI exists in the port's frontend tier (queued list, remove affordance, the "{n} more" / "Show less" overflow) | the only `Queued` in the tier is the file-upload plane: `src/file_field.rs:191` `FileUploadState::Queued` → literal `"Waiting"` at `:617`; 0 matches for queue/*progressbar* in `front-ui/src` (39 `.rs`, 4 `.css`) | OPEN |
| #201-l | `assets/animations.css` ships the reference's hashed keyframe names (`shimmer-wave-s1mdoo3h`, `blink-s1wm3at`, `_defaultIdle_15z29_1`, …) but no chat element consumes them | `assets/chat.css` has 0 `animation:` declarations (reference animates only the two avatar eye spans, `_defaultIdle_15z29_1 5.19s ease-in-out`) | OPEN |
| #201-m | `/chat` structure: 239/215 → 288/210 nodes/visible; tag deltas `a 2→10`, `button 15→20`, `svg 19→31`, `path 41→82`, `div 86→50`, `nav/header/main/kbd 0→n` | shell additions in `src/layout.rs` (drawer links, `⌘K` at `:1033`/`:1035`), icon-per-instance cost in `assets/chat.css` | OPEN as a census, no single fix |
| #201-n | document extent 1840×900 → 1440×900: the reference parks a 400px side panel at `[1440,0,400×900]`, the port reserves 220px for the left drawer and parks nothing | `assets/style.css:302` `.workspace-shell { grid-template-columns: 220px … }`, token `tokens-light.css:1046`; the port's parked node is the action portal at `pages/chat.rs:477` (`top: -9999px`) | OPEN |
| #201-o | route-scope gap, not an absent control: on `/chat` the command-menu trigger is a pair (both halves, both themes, `rect [1404, 11.5, 24×24]`, icon colour p3 0.4 light / 0.702 dark, 3 svg shapes each, transition the tenth of #201-a), but on `/objects/...` the **reference still resolves it** (`found: true`, same rect) and the **port does not** (`found: false`, both themes, 2 fresh tokens each) — the reference can open the AI panel from a record page, the port cannot | `pages/chat.rs:77-95` (the slot + `button.chat-icon-button`, `data-click-outside-id="page-header-side-panel-button"`), mounted only inside the chat view at `:423` and `:485`; `CAPTURE_{light,dark}_menu_RC=0` in `/tmp/cs2-port-menu2.log`, `/tmp/cs2-ref-menu2.log` | OPEN |
| #201-q | drawer collapse glyph: same `button[aria-label=Collapse sidebar]` at `[188, 11.5, 24×24]` and same svg rect `[193, 16.5, 14×14]`, but reference `layout-sidebar-left-collapse` (3 paths, hidden by its wrapper span) → port `chevrons-left` (2 paths, no `aria-hidden` anywhere inside the button); the only colour-census DIFF (15 of 16 controls identical on `iconColor`/`iconFill`/`iconStroke`/shape count in each theme) | `front-app/src/layout.rs:1051-1054` (the `drawer_collapsed` conditional picks `IconChevronRight`/`IconChevronsLeft`); the reference glyph is already in the port's table at `front-ui/src/icons/generated.rs:19863` with 0 exported wrappers, and `front-ui/src/icons.rs:112` takes `aria_hidden` | OPEN, call-site only |
| #201-r | `button[aria-label=Edit navigation]` at the identical `[186, 98, 24×24]` with the identical svg rect `[191, 103, 14×14]`: reference `tool` (1 path, hidden) → port `pencil` (2 paths, not hidden) | `front-app/src/layout.rs:1098-1099`; def present at `front-ui/src/icons/generated.rs:31175`, no exported wrapper | OPEN, call-site only |
| #201-s | `button[aria-label=Search]` at the identical `[162, 11.5, 24×24]` renders the identical glyph at the identical `[167, 16.5, 14×14]` with 2 paths on both sides — the only difference is that the reference wraps it in `span._icon_1tycy_223[aria-hidden=true]` and the port exposes it | `front-app/src/layout.rs:1043` (`<IconSearch size=14 color=FONT_SECONDARY />`, no wrapper, no `aria_hidden`); a second unhidden `search` svg sits at `[0,0,0,0]` on the port (the hidden `header.app-header`, #201-t) | OPEN, call-site only |
| #201-t | a11y wrapper rule: the reference hides every icon inside a button (`span._icon_1tycy_223`, 14 of 19 svgs) so 5 are exposed; the port hides chat icons only (`span.chat-button-icon`) so **13 of 31** are exposed, 7 of them laid out at `[0,0,0,0]` — the `header.app-header` the port keeps mounted under `workspace-shell is-bare-view` | `pages/chat.rs:99`/`:126`/`:163`/`:323`/`:372` (the only `chat-button-icon` wrappers); `layout.rs:1043`/`:1051-1054`/`:1098` (drawer icons with no wrapper); `aria_hidden` is absent-by-default, pinned at `front-ui/src/icons/tests.rs:265-271` | OPEN |
| #201-u | icon colour agreement is exact for the 16 paired controls but reached differently: reference `stroke="currentColor"` (the button colour cascades in) vs port `stroke="var(--t-font-color-secondary)"` pinned on the svg — the computed match only holds while the token and the button colour agree, so any hover/disabled divergence shows up as colour where the reference stays correct | `layout.rs:1043`/`:1052`/`:1054` pass `color=FONT_SECONDARY`; `front-ui/src/icons/generated.rs` emits the var per glyph | OPEN |
| #201-v | reference-only glyphs on `/chat`: `chevron-right` — the section-title disclosure, `svg` at `[76.69, 104, 12×12]` inside `div.section-title-container` (the port's `div.drawer-section-label` at `[8, 96, 204×28]` has no disclosure control at all, `layout.rs:1096-1100`) — plus `layout-sidebar-left-collapse`, `tool`, `number-123`. Port-only names (`bell`, `sun`, `user`, `building-skyscraper`, `layout-dashboard`, `notes`, `target-arrow`, `file`, `checkbox`, `chevrons-left`, `pencil`) are mostly the seeded object rows and the drawer: the reference workspace lists one object (`number-123` at `[13,132,16×16]`, `a.navigation-drawer-item`), the port lists seven | icon census `python3 rust/parity/chat-surface-2/icon-census.py <theme>` (identical in light and dark, both halves); no `chevron-right` svg exists anywhere in the port's `/chat` dump (only `chevron-down` on the switcher and `chevrons-left` on collapse) | OPEN |
| #201-w | the composer is static markup, not an editor: `contenteditable` lets the DOM accept text (`editorFinal.text = "probe"` on both halves) but no input path — `cdp-insertText`, `execCommand`, per-character `Input.dispatchKeyEvent` — flips any control, and the port never gains the reference's `ProseMirror-focused` class. `pmViewDesc` is `null` on both halves, so the residual the typing legs add (~6.6 k px light, ~26 k px dark, §9.7) is focus state the port cannot enter | `pages/chat.rs:246-268` (`ChatComposer`), `:252-262` the hard-coded `.tiptap` block; 0 hits for `tiptap\|prosemirror` in `crates/front-app/Cargo.toml` and `crates/front-ui/Cargo.toml`; `assets/chat.css:395-402` styles it visually only | OPEN |
| #201-p | queued / running / finished run states: no observation on either half — the affordance-by-affordance pair is in `NOTES.md` §9.9 (queued list, streaming shimmer, disabled composer, spinner vs skeleton, progress ring) | same guard both halves (`AddQueryToEventStream` aborted on every navigation), no AI provider configured, empty thread list | BLOCKED pair, see `NOTES.md` §4 + §9.9 |
| #201-x | the drawer/main separator sits on the wrong edge on the port, so the whole main area is 1 px narrower and shifted 1 px right: `.workspace-main { border-left: 1px solid … }` inside `@media (min-width: 769px)` eats into the `minmax(0, 1fr)` grid column (the drawer's own `border-right` is zeroed in the same block), and with `* { box-sizing: border-box }` the surface div measures `[221, 0, 1219, 900]` where the reference's `div[data-page-surface="main"]` measures `[220, 0, 1220, 900]`. Every descendant inherits `+1 x / −1 w`, which is why it is 6 deltas per leg (a `width` style delta plus a `geometry` delta on each of the first three pre-order nodes) and 84 of the 294 pair deltas | `front-app/assets/drawer-tabs.css:101-103` (the border) with `:93-99` (`border-right: 0`), `front-app/assets/style.css:17` and `:302` (`grid-template-columns: 220px minmax(0, 1fr)`), `front-app/src/pages/chat.rs:384`; reference drawer chain `div.sv8w7uw` `[0, 0, 220, 900]` | OPEN, one declaration (`NOTES.md` §10) |
| #201-y | `/agents` was paired and is **not decidable two-sided**: the reference's main region is its own error card (`"Something went wrong"` / `"We could not load your Agents. Please try again later."`, 153 nodes / 139 visible) while the port renders a real 200-node agents page with an empty-state CTA (132 visible), so the 105 deltas per theme — 96 of them `structural` (32 `tag`, 45 `style`, 10 `attribute`, 3 `text`, 5 `geometry`) — measure an error boundary against a list. Both halves issued `FindManyAgents` and only `AddQueryToEventStream` was aborted by the read-only guard, so the failure is the reference's, not the instrument's | `artifacts/pairs/agents-{light,dark}.json` + `-pixel.json` (92,546 px / 1.785 % light, 90,945 px / 1.754 % dark vs ≤0.43 % on every chat leg), `NOTES.md` §10; deciding it needs one agent row in the READ-ONLY reference workspace | UNMEASURED pair (reference-side), not a residual |
| #201-z | the run-queueing contract is complete on the port's server and has no consumer in the frontend tier: `send_result` returns `queued`, the queue is written, aged and promoted server-side, and six pins assert the semantics — but `pages/chat.rs` never issues a send (0 `queue` matches in 753 lines, 0 `sendChatMessage` anywhere in `crates/front-app/src/**`, 0 signals and 0 event handlers in the file), so no browser state can show a queued row. The reference's UI tier for the same behaviour is anchored in `NOTES.md` §11 (list mounted in the chat tab, collapse at 3, `Queued` header + remaining count, per-row `Remove queued message` gated by ownership/read-only, `sendChatMessage.queued` driving the optimistic row, subscription teardown clearing the family state) | server: `server/src/ai/chat.rs:285-299` (`send_result`), `:886`/`:892` (`write_queued_message` → `insert_queued_message`), `:986` (`oldest_queued_message`), `:1005` (`promote_queued_message`), `:1433`/`:1437` (has-backlog branch), `server/src/metadata/api/selection.rs:2354-2364` (`SendChatMessageResult`), pins `ai/chat.rs:2181`/`:2191-2195`/`:2962-3023`; frontend: `front-app/src/pages/chat.rs` (`:384` surface, `:295`/`:301`/`:313`/`:320` the literal disabled attributes, pins `:699-700`) | OPEN, frontend tier |
| #201-aa | the AI-settings plane does **not** pair to zero: 12 legs (six screens × two themes) carry 10,735 deltas and 5.76–9.93 % differing pixels, and the shape of the residual is content, not styling — the port renders **one** panel for every URL (438 nodes, `Quick install / Manual configuration / Other clients`, on both the hash and the path form) while the reference changes content per hash (603 `#mcp` / 350 `#models` / 210 `#skills` / 9,193 `#tools` / 194 `#usage`); the reference's `#overview` falls back to the same install panel as `#mcp` (byte-different dumps, identical compared tree and identical pixel counts), and past index 438 the differ compares nothing, so those legs are a floor | `front-app/src/settings.rs:2749` (`leaf_tab_index`) and `:3356`–`:3560` (`AiSettings`, 0 route reads, 0 signals); the pair had to root the port at `main.workspace-main` because no settings node carries `data-page-surface` (#201-e); `artifacts/pairs-settings/` + `rust/parity/chat-surface-2/pair-settings.py`, `NOTES.md` §10.1 | OPEN, frontend tier |

Measured pixel pairs (port vs reference, both halves 2880×1800 = 1440×900 @ DPR 2, so `sameSize: true`
and no rescaling; `compare-objects-plane-pixels.py`, no colour-space conversion; 8 pairs × 2 tolerances =
16 legs, every `PIX_*_RC=0` and `PIXDIFF_DONE` in `/tmp/cs2-pixdiff-all.log`, JSONs staged under
`artifacts/pixdiff/`):

| pair | tolerance 2 | tolerance 8 |
| --- | --- | --- |
| `/chat` light | 789,211 (15.224 %) | **15,616 (0.3012 %)** |
| `/chat/<uuid>` light | 788,469 (15.210 %) | **14,908 (0.2876 %)** |
| `/chat` light after the 3-path typing probe | 815,425 (15.730 %) | **22,267 (0.4295 %)** |
| `/chat/<uuid>` light typing | 788,469 (15.210 %) | 14,908 (0.2876 %) |
| `/chat` dark | 46,113 (0.890 %) | **22,263 (0.4295 %)** |
| `/chat/<uuid>` dark | 45,366 (0.875 %) | 21,561 (0.4159 %) |
| `/chat` dark typing | 72,356 (1.396 %) | 48,445 (0.9345 %) |
| `/chat/<uuid>` dark typing | 45,366 (0.875 %) | 21,561 (0.4159 %) |

The light tolerance-2 figure is dominated by display-p3-vs-sRGB rendering of the *same* token colour
(dark is not: 46 k vs 789 k); the tolerance-8 set is the same residual family the batch-S leg measured
(15,234 px / 0.002939 after p3→sRGB, `:11061` on this tip). Two readings carry more than the totals: the
thread-route typing pair **is** the thread-route idle pair byte-for-byte, because neither half renders a
composer at `/chat/<uuid>`; and typing adds ~6.6 k px (light) / ~26 k px (dark) on the `/chat` pair,
which is the focus state recorded in #201-w rather than a different string — both editors hold `probe`
at the same rect `[472, 552, 718×24]`.

Ownership: rows a–g and l are `front-app/assets/**` + one class/attribute in `settings.rs` — the
frontend tier belongs to the ui-parity lane (`fa9e2d22-d141-5749-a422-4e9ff1a2c3da`), so they are
reported here, not edited. Row x is the same assets tier (`front-app/assets/drawer-tabs.css`) and is a
one-declaration move. Row aa is the settings plane, the ui-parity lane's tier as well (`settings.rs`
plus the missing `data-page-surface`, #201-e); it is reported, not edited. Rows q–v are all `front-app/src/layout.rs` call sites (glyph name, an
`aria_hidden` prop, a wrapper span) — no `front-ui/**` change is needed, the glyphs and the prop already
exist, so this is the same tier the ui-parity lane owns. Rows w and z are the composer's missing editor
and the queueing UI's missing frontend tier, both of which belong to the `pages/chat.rs` owner. Row y is
not an ownership question: it needs a seeded agent in the reference workspace, which the read-only
constraint puts on the coordinator. Rows i–k are the chat surface's missing data/reactive layer and
need the `pages/chat.rs` owner plus the metadata-plane lanes (28 of the `/metadata` AI roots behind
`BLOCKED-STUB`). Row h is a routing decision for the coordinator: one addressing form, not both.

### `framing:POST /rest/ai/generate-text` is a seeded-role asymmetry, not a guard-order bug (2026-12-04, `feature/rest-dispatch-2`)

The post-AM ledger reports `| rest-framing | framing | framing | http 400 ct=application/json;
charset=utf-8 len=111/111 | http 200 ... len=103/103 | routes/mod.rs:45 | 2 |` and the batch-AM
artifact carries the second case:

```
{"path": "/rest/ai/generate-text", "method": "post", "cause": "guard-order",
 "reference": "http 403 ct=application/json; charset=utf-8 len=131/131",
 "port":      "http 400 ct=application/json; charset=utf-8 len=99/99"}
```

`rust/parity/backend/api-surface-diff-2026-12-04-7d8973f0-seeded.json` (gitignored; measured 2026-12-04
17:27 local on the tree that already contains `694da39d`, binary mtime 17:22:38).

**The `guard-order` label does not describe this pair.** `framing_cause`
(`rust/tools/api-surface-diff.py:5983`) returns `guard-order` for any case where the reference answers
a guard status and the port answers a parse-ish 400. The port's mount never parses a body: the handler
is `takes_over` → permission-flag check → deny-or-delegate
(`rust/crates/server/src/routes/rest_app/ai_generate_text.rs:41-58`), the credential is extracted
before the handler runs (`AuthContext` is an extractor argument, and the no-auth frame is produced in
`auth/middleware.rs:407-453`), and the 400/99 byte body is the record dispatcher's
`BadRequestException: 'generate-text' is not a valid entity name` — the same 99-byte shape measured
for the reference's own `GET /rest/ai/generate-text`.

**Measured cause chain.**

| link | evidence |
| --- | --- |
| the framing leg is credentialed on both sides | `run_rest_framing(add, ref_creds, ref_token, port_token)` at `rust/tools/api-surface-diff.py:6070`, probes at `:6084-6086` with `framing_headers(origin, token, method)`, body `{}` at `:164` |
| the port probe identity is the parity Admin | `rust/tools/mint-port-token.py:54,86-88` signs in the `nudge-parity-creds` user in workspace `225e7928-607e-438c-b6c2-950a7b675206` (the `WS` the measure script pins at `measure-batch-ledger.sh:22`) |
| `AI` is a tool-bucket flag | `"AI"` is the first entry of `TOOL_PERMISSION_FLAGS`, `rust/crates/server/src/permissions/model.rs:44` |
| tool-bucket flags are granted by the wide-access boolean | `has_permission_flag` = explicit row `|| role.can_access_all_tools`, `rust/crates/server/src/permissions/settings.rs:25-32`; per-role set built at `permissions/loader.rs:393,418`; consumed by `current_user_workspace_permissions_for_auth` at `settings.rs:184-196` |
| the port's Admin has that boolean ON | `psql nudge_ui_parity`: `Admin canAccessAllTools=true canUpdateAllSettings=true`, `Member ...=false` (workspace `225e7928-…`, 2 rows) |
| the reference's Admin has it OFF | `POST /metadata` `query { currentUser { workspaceMembers { roles { label canAccessAllTools } } } }` → `Admin canAccessAllTools:false` on all three members (measured 2026-12-04, reference read-only, a query not a mutation) |
| the rules themselves agree | upstream `has-role-wide-access-to-permission-flag.util.ts` is `TOOL_PERMISSION_FLAGS.includes(flag) ? canAccessAllTools : canUpdateAllSettings`, and `is-permission-flag-granted-to-flat-role.util.ts` ORs it with the explicit rows - the port's `settings.rs:25-32` is that same expression |

So the port's AI gate is behaving as both stacks' code says it should: the credential carries a role
with `canAccessAllTools=true`, therefore `permissionFlags` includes `AI`, therefore the mount delegates
and the dispatcher answers 400/99. The reference denies because its Admin role carries
`canAccessAllTools=false` - a seed difference, not a route difference.

**What would close the row, and who owns it.** Either the parity fixture's Admin role matches the
reference deployment (`canAccessAllTools=false`, `rust/tools/seed-parity-fixture.py` - shared by every
lane, so the coordinator's call, and it moves other flag-gated legs), or the ledger annotates this case
as probe-identity-dependent. What will NOT close it honestly is a route-level override inside
`ai_generate_text.rs` that ignores the port's own `permissionFlags` payload: that would make this one
leg agree while every other AI-flag surface keeps the engine's answer, and it would be a route
contradicting the permissions engine rather than parity.

**Still unmeasured here** (environment, not scope): the port half of the two-sided capture for the
credentialed POST. This lane's build target `/tmp/nudge-target-rest-dispatch-2` was deleted mid-turn
10:15-10:18Z and `df -k /` has since hovered at 7.2-9.6 GiB against the 8,000,000 KiB floor, so a cold
`cargo build -p nudge-server -j 2` was not started and no flip was run against a mount-less or
flag-widened binary. The flip table for the denial legs is in
`rust/parity/rest-dispatch-2/ai-294-2026-12-04/README.md`.
 f773c3fb

## Core-plane `__schema` residuals that no ledger row scores (2026-12-04, lane `83964a70…`, tip `26a7124a`)

These are open rows, not parity claims. Each one is a measured divergence in the area the member-typing / cursor
block touched (`query/entry/{schema,graphql}.rs`), listed because the published instrument has no leg that would
ever surface it. Captures: `rust/parity/core-filter-member-types-2026-12-04/` (`legs.md`, `flip-pins.md`,
`measure.md`, `filter-members-two-sided.json`, `reference-member-types.json`) and
`rust/parity/core-filter-operator-contract-2026-12-04/probe-operator-contract.py`.

| # | state | measured divergence | anchor | who can close it |
| --- | --- | --- | --- | --- |
| (a1) | OPEN, deliberate | 3 filter members keep the `JSON` fallback: `DATE`, `MULTI_SELECT`, `RATING`. The reference declares no `DateFilter` / `MultiSelectFilter` / `RatingFilter` on either of its views (664-type core, 730-type metadata), and neither side's parity workspace carries a field of those three types (`reference-member-types.json` `fieldTypes`: the string `"DATE"`, `"MULTI_SELECT"`, `"RATING"` each occur 0 times, against 29 `TS_VECTOR` / 29 `POSITION` / 8 `NUMERIC`), so there is nothing to type them with | `schema.rs:729` (the only live `JSON` fallback in the filter builder); fallback count pinned at exactly 3 by `filter_input_members_take_the_measured_reference_filter_type_per_field` | needs a seed field first: `rust/tools/seed-parity-fixture.py` has no `DATE`/`MULTI_SELECT`/`RATING` field in the parity workspace - that seed gap is the coordinator's, and the reference type name still has to be measured after it |
| (a2) | OPEN, not a filter surface | the relation-target `JSON` sentinel is a record-input fallback, not a filter member: `relation_target_name` returns `"JSON"` when `relation_target_object_metadata_id` is absent, `relation_target_names` filters it out, and the record SDL paths fall back to `"JSON"` for an unresolved MANY_TO_ONE / ONE_TO_MANY target. The brief's `schema.rs:937` "types filter members JSON" is that sentinel | `schema.rs:987`/`:992`, consumer `:1628`/`:1635`, SDL fallbacks `:344`/`:357` | closed as a premise correction; a real fix is "refuse to emit the member when the target is unresolved", which changes the record-input surface and needs its own gate |
| (a3) | OPEN | filter member **sequence** is unrelated between the planes even though the member set and every member type now agree (6/6 objects `setEqual: true`, `portOnly: []`, `referenceOnly: []`): the port emits `and, not, or` at indices 0-2 where the reference emits them last (15/18, 10/13, 18/21, 17/20, 14/17, 22/25), and the field members themselves share a longest common prefix of **0** on all six objects (company ref `updatedBy, domainName, name, accountOwnerId` vs port `domainName, annualRevenue, updatedAt, name`) | `schema.rs:695` `group_by_filter_input_fields` emits self-refs first, then iterates `object.fields` in metadata-row order | the reference's order is its own metadata row order, which the port cannot reproduce from any stable field attribute it stores; the coordinator has to decide whether member order is a parity target at all - no differ leg reads it |
| (a4) | OPEN | connection `edges` list nullability: measured 0/6 agree on the core planes - the reference declares `[PersonEdge!]!`, `[CompanyEdge!]!`, `[TaskEdge!]!`, `[NoteEdge!]!`, `[WorkspaceMemberEdge!]!`, `[OpportunityEdge!]!`; the port declares the same lists **without** the outer non-null. `pageInfo` agrees (both `PageInfo!`) | `graphql.rs:5491` `connection_fields.push(field_entry("edges", list(non_null(named_type(&edge_name)))))` + the SDL emitter beside it | inside `graphql.rs` (this lane) - one wrapper, but every `<Object>Connection` spec and the SDL text move, and any pin that currently asserts `[XEdge!]` has to be re-read first, so it belongs in the next block, not in the middle of a running gate |
| (b) | OPEN, held by decision | #289: 6 `op-extra` rows, of which only `abortFileUpload` is a core-plane root. `abortFileUpload` stays accepted by decision (brief item e). The reference's core plane does not declare the three file-upload mutation roots at the same names, and 5 of the 6 rows are answered in `metadata/**`, not in this lane's files | port anchors, current tip: name list `graphql.rs:3831`-`:3833`, dispatch arms `:3905`/`:3909`, spec decl `:5297`-`:5316`, deep asserts `:6476`/`:6490`. Differ anchors: `metadata/api/selection.rs:4284` (`FileWithSignedUrl!`), `:4313` (`FileUploadTarget!`), `query/entry/graphql.rs:3833` (`Boolean!`), `metadata/api/handlers.rs:251` (`Workspace`), `metadata/api/selection.rs:4229` (`[RecordPermissionsResult!]!`), `metadata/builders.rs:96` (`SearchResultConnection!`) | `9162a9af…` owns the 5 `metadata/**` anchors; the core `Boolean!` row and the re-score request belong to the instrument. The brief's anchors `graphql.rs:6178/6422/6910/12149/7607-7621` are stale on the current tip - they now read blank / `.bind(seeded.workspace_id)` / `#[tokio::test]` / `"Total Count Reader"` |
| (c) | CLOSED as a premise correction, seed gap remains | #230b's two rows: the port **does** declare `RichTextFilterInput` (3 inputFields, `blocknote` marked deprecated) and so does the reference on its core plane - `:3001/graphql` (664 types) declares both `RichText` and `RichTextFilterInput`, and `blocknote` is deprecated there too. So `__type:null` was never the answer, and "the object spec omits blocknote" is a deprecated-member visibility question - see (d) | type-presence census over all four views: REF-CORE 664 types declares `RichText`,`RichTextFilterInput`; REF-META 730 types declares `RichTextBody`,`IndexFilter` (no `RichText`); PORT-CORE 680 declares `RichText`,`RichTextFilterInput`; the port's `:3091/metadata` answers no `__schema` (`ERR 'data'`) | the residual is the seed gap in (a1) plus the visibility bug in (d); `RichTextBody`/`IndexFilter` are metadata-plane names, so that half is `9162a9af…` |
| (d) | OPEN, new | the introspection responder ignores `includeDeprecated`'s spec default of `false`, so the port's default view leaks deprecated members. Same type, same plane: on `:3001/graphql` `RichTextFilterInput` and `RichText` each answer 2 members with `includeDeprecated` omitted/false and 3 with `true` (`blocknote` hidden by default). On `:3091/graphql` both answer **3 on both views** - nothing is hidden. The reference's metadata plane follows the spec too: `RichTextBody` 2 vs 3 (`blocknote`), `IndexFilter` 3 vs 4 (`isCustom`) | render slots `graphql.rs:5865` (`fields`), `:5897` (`enumValues`), `:5908` (`inputFields`) never consult `selection.argument("includeDeprecated")`; the meta-schema declares the argument at `:4510`/`:4516`/`:4521`/`:4550`/`:4590`, and the presence/default pins at `:8924`-`:8930` only check the *declaration*. Capture: `rust/parity/core-filter-member-types-2026-12-04/include-deprecated-two-sided.json` from `probe-include-deprecated.py` | inside `graphql.rs` (this lane), but a fix changes every consumer that reads the default view - the parity instrument itself passes `includeDeprecated: true` explicitly at `:7970`/`:8447`/`:8480`/`:8508`, which is why 0 ledger rows point at this |
| (e) | OPEN, outside this lane's files | the operator contract is enforced by the runtime validator, not by the declared input types: `AGREE 7/8` shapes two-sided before and after the typing change. The brief's premise "the reference rejects `is: "nope"` where the port accepted it" is false - both answer `BAD_USER_INPUT` `Invalid filter value for "is" operator. Expected "NULL" or "NOT_NULL"`. Two shapes survive: `like: 5` (reference rejects `Filter operator "like" requires a string value for field "jobTitle", got number`, port **accepts** it) and `in: "a"` (both reject, message text differs: reference `Filter operator "in" requires an array value for field jobTitle` vs port `Invalid filter value for field jobTitle. Expected non-empty array`) | `query/filter/model.rs:130` `validate_operator_and_operand`, `:161` `validate_is_operand`, `:241` the non-empty-array message; there is no string-operand validator for `like`/`ilike` | whoever owns `query/filter/**` - not this lane (`graphql.rs`/`schema.rs` only), and the declared type names have no coercion effect on either plane |

Probe note for the next reader: `__Field` has `isDeprecated`, not `deprecated`. A `__type { fields { name deprecated } }`
selection fails validation and every leg of the probe reads `TYPE_NULL` on both sides - that false negative is what made
an earlier pass of this investigation report the four deprecation types as undeclared.
 9e2be93c

### Keyboard-shortcuts dialog — the port had no such surface; it does now (UI parity lane, 2026-12-04, lane tip `3fb93881`)

The reference opens a **Keyboard shortcuts** dialog on `shift+/`; the port had no such surface at
all (`hotkeys.rs` was a combo parser with no help surface). Two-sided capture:
`rust/parity/ui-parity-2026-12-04/shortcuts-dialog-{reference,port}.json` (+ PNGs).

| property | reference | port (before) | port (after) |
|---|---|---|---|
| trigger | `shift+/` opens the dialog | nothing | `shift+/` opens the dialog |
| dialog box | 400 wide, centred (`x 520`), radius 16, padding 0 | — | 400 wide, centred (`x 520`), radius 16, padding 0 |
| open/close animation | `transition: opacity 0.3s ease-out` | — | `opacity 0.3s ease-out` |
| close control | `tabler-icon-x` 16×16, stroke `color(display-p3 0.702 0.702 0.702)`, stroke-width 2px, `aria-label="Close keyboard shortcuts"` | — | identical |
| focus on open | the close button | — | the close button |
| Escape | closes the dialog | — | closes the dialog |
| content | three groups (Table / Side Panel / General) with the reference's rows | — | the port's own bindings in the same three groups |

Implementation: `rust/crates/front-app/src/hotkeys.rs` owns the shortcut map
(`SHORTCUT_GROUPS`), the dialog (`KeyboardShortcutsDialog`) and the window-level trigger
(`install_shortcut_trigger`); `rust/crates/front-ui/src/components/dialog.rs` gained the
optional close control (`close` / `close_label`, the `t-dialog-close` class); the record index
installs the trigger and renders the dialog. Pin
`the_shortcuts_dialog_renders_the_reference_groups_and_close_control`, flip-proven by
`rust/parity/ui-parity-2026-12-04/flip-shortcuts-and-panel.sh` (S1 the close control removed,
S2 a group removed — each `rc 101`, each restore `rc 0` and byte-identical).

**Residual:** the reference's focus ring on the close button is a themed
`2px solid color(display-p3 0.276 0.384 0.837)`; the port's is the browser default
(`rgb(0, 95, 204) auto 1px`). The reference's shortcut LIST is Twenty's own map; the port lists
its own bindings (the same three groups).

### The reference's row focus is VISUAL, the port's is DOM focus (OPEN, measured)

Measured on the same capture (`shortcuts-dialog-{reference,port}.json`, the `arrow-down` step):

| | reference | port |
|---|---|---|
| after `ArrowDown` | the row carries **`data-focused="true"`** (idle rows carry `data-focused="false"`) | the row carries no focused marker |
| `document.activeElement` | stays on the **body** | moves to the **row** (`record-table-row`) |
| the focused row's own computed style | unchanged (no outline / background / shadow change) | the row is focused natively |

Port sites to change: `rust/crates/front-app/src/record_index.rs` — the grid's ArrowUp/ArrowDown
handlers call `focus_row_at(next)` (the DOM focus call defined at
`rust/crates/front-app/src/hotkeys.rs:149`), and the rows are `tabindex="0"`, so the row's own
`on:keydown` is what activates a record. Porting the reference means the grid keeps the DOM
focus where it is, marks the focused row with `data-focused="true"`, renders the reference's
focus ring on that row, and moves the Enter/activate path onto the grid's handler (reading the
tracked focused index) instead of the row's own key handler. **Not implemented in this pass** —
the reference's ring is not on the row element itself, so the ring's exact surface is still
unmeasured.

### The side panel opens as a `?panel=` overlay on the list route (UI parity lane, 2026-12-04)

`rust/crates/front-app/src/side_panel.rs` now implements the reference's route shape: the
panel's target rides in a `?panel=` query parameter and the list route is preserved, instead of
the list route being replaced by the record route.

| | reference | port (before) | port (after) |
|---|---|---|---|
| URL after opening a record | `/objects/people?panel=%2Fobjects%2Fpeople%2F<uuid>` — the list route survives | `/objects/people/<uuid>` — the list route was replaced | `/objects/people?panel=%2Fobjects%2Fpeople%2F<uuid>` |
| the panel's class | an overlay | `routed-record-side-panel-shell` (the routed mode) | the overlay mode (no `routed-` marker) |
| closing | back to the list route | back to the list route | back to the list route, with the `panel=` parameter dropped and the other query parameters kept |

Implementation: `parse_panel_overlay` / `panel_overlay_route` / `list_search_without_panel` in
`side_panel.rs`; the record index's row activation now navigates to the overlay route.
Pin `the_panel_opens_as_an_overlay_query_on_the_list_route`, flip-proven by
`flip-shortcuts-and-panel.sh` (S3 the panel query no longer encoded, S4 the close no longer
drops it — each `rc 101`, each restore `rc 0` and byte-identical).

**Residual:** the reference's panel parameter carries the **singular** record route
(`/object/person/<uuid>`); the port carries its own plural route shape
(`/objects/people/<uuid>`), which is the port's route convention everywhere else.

### The empty-state live proof is blocked by the WORKSPACE, not by a stale binary (UI parity lane, 2026-12-04)

Rebuilt the server from this worktree (`cargo build -p nudge-server` → `SERVER_BUILD_RC=0`), swapped
it into the lane's instance on `:3089` and re-ran the metadata census: the fresh binary still
publishes **10 objects without `opportunity`**, exactly like the binary it replaced. The
re-seed (`python3 rust/tools/seed-parity-fixture.py nudge_ui_parity`, `SEED_RC=0`) reports
`workspace already present: 225e7928-607e-438c-b6c2-950a7b675206` and never re-creates the
standard objects — that workspace was created before `opportunity` was added to
`rust/crates/server/src/standard_objects.rs:234`, and the seed script reuses an existing
workspace instead of signing up a new one. **The two column lists match by construction:**

| reference (measured, `/objects/opportunities`) | port (`rust/crates/server/src/standard_objects.rs:234`) |
|---|---|
| Name, Amount, Created by, Close date, Company, Point of Contact | `name`, `amount`, `createdBy`, `closeDate`, `company`, `pointOfContact` — the same six, in the same order |

A live pair needs a parity workspace created **after** that change (a fresh signup seeds the
standard objects); the fixture seeder alone cannot add them.
 8d28f5f9
