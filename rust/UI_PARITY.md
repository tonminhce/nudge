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
- Runtime workspace metadata uses a single-flight cache with revision-based
  invalidation; current-user permissions and public client config feed command and
  settings context. Conditional availability uses a bounded safe expression parser.
- Remaining: authenticated cache refresh and metadata-event E2E.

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
- The `Creation date` cell text, read from the rendered DOM of both grids for
  the same record (`createdAt` = `2026-11-28T16:44:12.635072Z`), captured on
  2026-12-01 within the same local day so the day count is comparable
  (`parity/ui/objects-reference.json` and `parity/ui/objects-nudge.json`):
  ```
  REFERENCE  record-table-cell-people-<viewId>-5-<recordId>  "3 days ago"
  NUDGE      .record-table-row [role=cell]:nth-of-type(7)     "3 days ago"
  ```
  Before the timezone fix Nudge rendered `2 days ago` for that same row; the
  port was truncating to the UTC start of day while the reference truncates to
  the start of day of the browser timezone (`16:44Z` is `23:44` at `UTC+7`, and
  the capture instant `17:20Z` is already the next local day). The two strings
  are now equal character by character for this record; that single column is
  all this measurement covers, and the grid as a whole still differs by the row
  count, the `Add New` row and the toolbar, listed in the open tasks below.
  The reference cell nodes carry the class `record-table-cell-content` and are
  addressed by the id `record-table-cell-people-<viewId>-<column>-<recordId>`,
  so the reference selectors of the `objects` scenario in
  `rust/tools/ui-parity-scenarios.mjs:224` (`.table-cell-0-5
  .record-table-cell-display`) do not match this reference build and report
  `found: false`; the text above comes from a direct DOM read of those ids.
  The relative distance is now computed in the timezone of the browser
  (`local_offset_minutes` in `crates/front-core/src/date_format.rs`, read from
  `js_sys::Date::get_timezone_offset`), because the upstream chain resolves the
  instant through the user timezone before it truncates:
  `DateTimeFieldDisplay` renders `DateTimeDisplay`, which calls
  `formatDateTimeString` and passes `dateFieldSettings`
  (`packages/twenty-front/src/modules/object-record/record-field/ui/meta-types/display/components/DateTimeFieldDisplay.tsx`,
  `packages/twenty-front/src/modules/ui/field/display/components/DateTimeDisplay.tsx`),
  and `formatDateTimeString` sends `displayFormat: RELATIVE` to
  `formatDateISOStringToRelativeDate`, which takes `Temporal.Now.zonedDateTimeISO(timeZone)`,
  compares `target.until(now, { largestUnit: 'day' }).days`, and for a gap of a
  day or more calls `formatDistance(target.startOfDay(), now.startOfDay(), { addSuffix: true })`
  without `includeSeconds`
  (`packages/twenty-front/src/modules/object-record/record-field/ui/utils/formatDateTimeString.ts:31`,
  `packages/twenty-front/src/modules/localization/utils/formatDateISOStringToRelativeDate.ts:47`).
  That start-of-day truncation in the user timezone is what turns the earlier
  `2 days ago` of the port into the `3 days ago` of the reference for the same
  `createdAt` of `2026-11-28T16:44:12.635072Z`. The reference member row carries
  `timeZone = 'system'`, `dateFormat = 'SYSTEM'`, `timeFormat = 'SYSTEM'` and
  `locale = 'en'`, so the browser timezone is the one in play
  (`resolveDateFormat` and `resolveTimeFormat` detect the concrete pattern from
  the locale, `packages/twenty-front/src/modules/localization/utils/resolveDateFormat.ts:4`).
  Open differences inside the same cell:
  - `DateTimeDisplay` renders a `TimeZoneAbbreviation` span next to the value;
    the port renders the text alone.
  - The non-relative branch upstream is
    `formatInTimeZone(date, timeZone, `${dateFormat} ${timeFormat}`)`, i.e.
    `MMM d, yyyy` plus `HH:mm` with a single space
    (`packages/twenty-front/src/modules/localization/utils/formatDateISOStringToDateTime.ts:26`,
    `packages/twenty-front/src/modules/localization/constants/DateFormat.ts`,
    `TimeFormat.ts`). The port borrows the `beautifyExactDateTime` pattern
    `MMM d, yyyy · HH:mm`, and the today shortening to `HH:mm`, from
    `packages/twenty-front/src/utils/date-utils.ts:75`, which is not the grid
    path: `beautifyExactDateTime`, `beautifyExactDate` and
    `beautifyPastDateRelativeToNow` have no production caller in Twenty 2.61.0,
    only their own tests. The port keeps them because the reference grid cannot
    show the exact form while `createdAt` is `RELATIVE`, and settling the exact
    form needs the user preferences of open task 7.
  - `FieldDateDisplayFormat.CUSTOM` (`customUnicodeDateFormat`) and the
    `isDayMaximumPrecision` Today/Yesterday/Tomorrow behaviour for timestamps
    are not implemented in the port.
  - An unparsable value upstream yields an empty string
    (`formatDateISOStringToDateTime.ts:19`); the port passes the raw text
    through, which keeps the record visible.
  - The port shifts by a fixed minute offset, so a named zone with a daylight
    saving change is not reproduced; `js_sys` exposes only the offset of the
    instant the cell renders.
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
12. The table has no aggregates row; the reference renders `Calculate`,
    `Unique of Emails`, `Empty of Phones` and `Earliest Creation date`.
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
