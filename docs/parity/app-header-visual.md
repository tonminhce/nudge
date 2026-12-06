# App header / tab bar / record cell — row-height and icon-box tiers

Provenance: port `main` at `8cfadf7a`, measured 2026-12-03T13:55Z.
Reference: the Twenty 2.61.0 checkout at
`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0` (source), plus the live
container at `http://127.0.0.1:3001`.

Status of this file, updated 2026-12-03T21:20:08Z (`date -u` printed, not inferred):

- **Clock discipline for this file:** timestamps below are of two kinds — ones
  printed by `date -u` next to the measurement (14:40:04Z, 14:49:15Z, 16:46:15Z,
  16:46:30Z, 17:07:12Z, 17:08:33Z, 21:20:08Z) and ones written from the pass window
  without a stamp (13:55Z, 14:2xZ, 14:4xZ). Only the first kind is exact; the others
  are approximate to ±20 min and are labelled as such where they matter.

- **A same-build, two-sided pair already exists in the repo** and supersedes the
  2026-12-01 one for every row-height and icon-box tier: see
  `Measured pair on the current build`. It is tracked on `main`
  (`89e9332e`, `rust/parity/people-index/…-2026-12-03-r9.json`, reference
  `:3001` × port `:3142`, captured 08:50:21Z / 08:50:27Z, viewport 1440×900 dpr 2,
  same single-row fixture) and its diff file reports **4** rows.
- Two "open" items from the 2026-12-01 pair are **instrument artifacts of that
  older selector set**, not divergences: the port header checkbox "28×14" and the
  head row "sticky vs static". Both measure equal on the r9 pair.
- The **created-by content difference** is now attributed to the seed data, not the
  cell renderer — the port's `Actor` shape equals the upstream fragment and its
  `-` fallback is pinned by a test. The reference row's own `createdByName` was
  never read, so its half of that attribution stays an inference (Open task 8).
- **`:3000` is pinned on both halves, separately** (Open task 7): its frontend bundle
  is current (served index byte-identical to `rust/crates/front-app/dist/index.html`,
  stamped 13:23Z) but its server process is a 2026-12-02T23:15:07Z binary, so DOM
  boxes from `:3000` are usable and API answers from it are not. The 48-vs-64 header
  reading is a CSS cascade answer, recorded as a dead-rule item (Open task 10).
- The **app-header / drawer band** still has only a port-side live measurement
  (`Live port chrome`); no reference half. No row in that section may be quoted as
  a parity verdict.
- One source-derived claim in the first pass was wrong and is corrected in
  place: the header band does **not** diverge by 1 px.
- A second source-derived claim was wrong and is corrected in place too: the port
  does **not** paint a 32 px row plus a 1 px row border. The live DOM on the
  current build reads `height: 33px` with `border-bottom: 0px none` on the row,
  because `record-table.css:170-172` (later chunk) overrides
  `style.css:334`'s 32 px exactly the way the 48 px band overrides its 64 px. See
  `Live current-build port re-check`.
- **The created-by content residual is closed by a live DOM measurement** on the
  current `:3000` build: the cell now renders `-` in the same 150×33 box the
  reference renders `-` in, so the r9 `System` was seed data. Open task 8(a) is
  closed by measurement; its (b) half (the reference row's own `createdByName`)
  remains unread and is still an inference.
- **`.app-header` measuring 0×0 is not a defect** and is now attributed to a rule,
  not to layout drift: `drawer-tabs.css:105-107`
  `.workspace-shell.is-bare-view .app-header, .workspace-shell.is-record-band
  .app-header { display: none }` inside `@media (min-width: 769px)`, with the shell
  reading `workspace-shell is-record-band` and `matchMedia('(min-width: 769px)')`
  true. The tracked r9 pair shows the reference puts its grid at y 88 too.
- **Instrument note:** every `:3000` DOM leg in this pass that produced numbers ran
  through Qoder's in-app browser, not through `ui-parity-cdp.mjs`. Six headless legs
  failed for harness reasons (task 7's history, task 11).

## Row-height tiers, both sides

| Tier | Reference (file:line) | Port (file:line) | Agree? |
| --- | --- | --- | --- |
| Row painted height | `object-record/record-table/constants/RecordTableRowHeight.ts:1` = 32 | **measured 33, not 32**: `style.css:334` declares `height:32px` but `record-table.css:170-173` `.record-table-head,.record-table-row{height:33px}` is a later chunk (`dist/index.html:85` vs `:80`) and wins at equal specificity | source said yes; **live DOM says the port paints 33, the reference paints 33 — equal, and for the same reason on neither side** |
| Virtualized row pitch | `record-table/virtualization/utils/getRowSlotTop.ts:4` = `(rowIndex+1) * (RECORD_TABLE_ROW_HEIGHT + 1)` = 33; slot box `RecordTableRowSlotContainer.tsx:8` = 33 | `rust/crates/front-app/src/record_index.rs:166` `ROW_HEIGHT = 33`, applied as `top: index * ROW_HEIGHT` at `:1928` and `:1987`, container height `:4470` | yes (source) |
| Header band height | `record-table-header/components/RecordTableHeader.tsx:21` = `RECORD_TABLE_ROW_HEIGHT + 1` = 33; measured head row **33** | `style.css:334` `.record-table-head{height:32px}` is **overridden** by `record-table.css:170-173` `height:33px` (later chunk) → measured head row **33**, computed `borderBottomWidth: 0px` | **yes — 33 = 33 (measured)**, corrects this file's first pass |
| Aggregate footer cell | `record-table-footer/components/RecordTableAggregateFooterCell.tsx:39` = 32 | `style.css:334` `.record-table-aggregates{height:32px}` | yes (source) |
| Dashboard widget row | (widget grid, not the record table) | `dashboard_widget_body.rs:37` `WIDGET_ROW_HEIGHT = 33` | unmeasured |

The `+ 1` on the reference side is the bottom border, stated in
`RecordTableHeader.tsx:15`: "Takes the first slot of the virtualized row grid,
pitched at `RECORD_TABLE_ROW_HEIGHT + 1` (bottom border)." **The box models are
opposite, and this pass measured it rather than deriving it.** The port's live row
reads `height: 33px`, `border-bottom: 0px none`, `box-sizing: border-box`
(`/tmp/inapp3000-deep.json`, `rowSelfCS`): the 33 is declared, not 32 + a border.
The 1 px line is drawn by the *cells* — `parity-cells.css:348-351`
`.record-table-row > .record-table-cell, .record-table-row > .cell-checkbox
{border-bottom:1px …}` inside `@media (min-width: 769px)`, while
`parity-cells.css:344-346` cancels `style.css:337`'s row border in the same media
block, and `record-table.css:175-177` adds the vertical rule
(`> .record-table-cell{border-right:1px …}`; measured `borderRightWidth: 1px` on
the cell, `0px` on the row). So on both sides a body row occupies 33 px of layout
and the separator is inside that box; the difference is *who declares it* — the
reference derives `32 + 1` in JS (`getRowSlotTop.ts:4`), the port declares 33 in a
CSS chunk that loads after the 32 px rule (`dist/index.html:85` vs `:80`). The
earlier sentence in this file claiming the port's border comes from
`style.css:337` inside a 32 box is superseded by the measured `borderBottom: 0px`.

## Measured DOM pair (tracked captures, 2026-12-01)

Files: `rust/parity/ui/name-column-294-ref-desktop-2026-12-01.json` ×
`rust/parity/ui/name-column-294-port-final-2026-12-01.json`, taken with
`rust/tools/capture-record-index.mjs`. Reference URL
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, port URL `127.0.0.1:3102`,
viewport 1440×500, `devicePixelRatio` 1, one fixture row (Bob Diaz), eight visible
fields. Both sides were live at capture time; the pair is 2 days older than
`main` at `8cfadf7a`.

| Band | Reference node (measured) | Port node (measured) | Delta |
| --- | --- | --- | --- |
| Tab bar | `.si9z1zl` 1207×39 at y 48, `borderBottom 0`; wrapper `s1kbw5ny` 1211×**40** at y 48, `borderBottom 1px` | `.record-index-toolbar` 1197×**40** at y 48, `borderBottom 1px` | none — 40 = 40 |
| Header band | `.s1jb8d3w` 1340×**33** at y 88, `borderBottom 0`, `position: sticky` | `.record-table-head` 1340×**33** at y 88, `borderBottom 1px`, `position: static` | none in height; **sticky vs static** is open |
| Header cells | drag 12×32 (`bb 1px`), checkbox 28×32 (`minWidth 28px`), fields 210×32 / 150×32 (`bb 1px`, `br 1px`) | `.record-header-cell` 210×32 / 150×32 (`bb 0`, `br 1px`), checkbox span 28×**14** | heights agree; checkbox box and border owner differ |
| Body row 0 | `.table-cell-0-0` 210×**33** at y 121 (`bb 1px`) | `.record-table-cell` 210×**32** at y 121 (`bb 0`, `br 1px`) | row top agrees at 121 = 88 + 33 |
| Add New | `.s1q977n` 210×32 at y 154 | label `.record-table-add-new-label` 210×16 at y 162 | instrument artifact, see note below |
| Aggregate footer | `.sysnldk` 1340×**32** at y 186 | `.record-table-aggregates` 1340×**32** at y 186 | none |

Why the port's band reads 33 while `style.css:334` declares `height: 32px` on
`.record-table-head`: `:336` flips the head to `display: flex` with
`align-items: normal`, `:339` pins the head children to
`box-sizing: border-box; height: 32px`, and the head row itself carries a
1 px bottom border — so the band is 32 content + 1 border. The reference reaches
the same 33 the other way round: its head row has `borderBottom 0` and each
`.header-cell` carries its own `borderBottom 1px`. Same painted band, different
border owner. The same split explains body rows: reference cell 33 (border inside
the cell), port cell 32 with the border on `.record-table-row` (`:337`).

**This 32-content-plus-border explanation is superseded for the current build** by
the live reading in `Live current-build port re-check`: the head row's computed
`height` is `33px` with `borderBottomWidth: 0px`, because
`record-table.css:170-173` declares `.record-table-head,.record-table-row{height:33px}`
in a chunk loaded at `dist/index.html:85`, after the `:334` 32 px rule at `:80`. The
`align-items: normal` / child-height story is still what makes the head *cells* 32
inside a 33 row, but the row's own 33 is declared, not assembled. Keep the paragraph
above as the 2026-12-01 reading; quote the measured one.

Instrument caveat that matters when re-reading these files: the port-side selector
set in `capture-record-index.mjs:65` resolves to inner content nodes where the
reference resolves to the column box. `.cell-checkbox` returns the 14 px span (the
input is 14×14 per `style.css:396`) and `addNewRow` returns the label, not the row.
A box delta on those two keys is therefore not evidence about the page — and one
of them produced a false positive here: this file first read the 28×14 on
`.cell-checkbox` as a divergence against the reference's 28×32. The r9 pair, whose
nudge side resolves the column box, measures 28×32 on both sides. See open task 5.

## Measured pair on the current build (tracked, 2026-12-03T08:50Z)

Files: `rust/parity/people-index/reference-people-2026-12-03-r9.json` ×
`nudge-people-2026-12-03-r9.json`, compared by
`diff-2026-12-03-r9.json` (`differenceCount` 4, `byKind` style 2 / structure 1 /
text 1), plus PNG twins. Reference origin
`http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, port origin
`http://127.0.0.1:3142` (that server is still listening: pid 21825). Same route
`/objects/people`, viewport 1440×900 `devicePixelRatio` 2, theme light, one
fixture row (Bob Diaz), eight visible fields, both `capturedAt` stamps 6 s apart.
Landed on `main` through `89e9332e`; the row-by-row attribution of the 390 → 4
progression lives in `rust/UI_PARITY.md:10335` onwards.

| Tier | Reference (measured) | Port (measured) | Δ |
| --- | --- | --- | --- |
| Header band | `.s1jb8d3w` 1340×**33** @ (221, 88), `position: sticky` | `.record-table-head` 1340×**33** @ (221, 88), `sticky` | none |
| Body row 0 | `.slojy2m` 1332×**33** @ (221, 121), `position: relative` | `.record-table-row` 1332×**33** @ (221, 121), `absolute` | height none; position open |
| Row checkbox cell | `.table-cell.record-table-column-checkbox` 28×**33** @ (233, 121), `minWidth 28px`, `sticky`, `left 12px` | same box 28×**33** @ (233, 121) (class also carries `cell-checkbox`) | none |
| Header checkbox cell | `.header-cell.record-table-column-checkbox` 28×**32** @ (233, 88) | `.record-table-head .cell-checkbox` 28×**32** @ (233, 88) | none |
| Field-0 cell | `.table-cell-0-0` 210×33 @ (261, 121) | 210×33 @ (261, 121) | none |
| Cell content box | `.record-table-cell-content` 209×32 @ (261, 121) | 209×32 @ (261, 121) | none |
| Cell inner box | `.sx4wx53` 201×32 @ (269, 121) | `.record-table-cell-inner` 201×32 @ (269, 121) | none |
| Name chip | `a._chip_i928o_1` 80.94×20 @ (269, 127), padding 4px | `div.t-chip` 80.94×20 @ (269, 127) | box none; tag `a` vs `div` open |
| Icon box inside the cell | `._root_1bbob_1` (avatar) **14×14** @ (273, 130), font 10px | `.t-avatar-root` **14×14** @ (273, 130) | none |
| Avatar glyph | 6.58×12 @ (276.7, 131) | 6.58×12 @ (276.7, 131) | none |
| Chip label | 54.94×16 @ (291, 129) | 54.94×16 @ (291, 129) | none |
| Add New row / cell | 1340×32 / 210×32 @ (261, 154) | identical | none |
| Add New plus icon | `.tabler-icon-plus` 14×14 @ (240, 162.5) | 14×14 @ (240, 163) | none (0.5 px subpixel) |
| Title icon | `.tabler-icon-user` **16×16** @ (233, 15.5) | 16×16 @ (233, 16) | none |
| Aggregate footer | `.sysnldk` 1340×**32** @ (221, 186), sticky | `.record-table-aggregates` 1340×32 @ (221, 186) | none |
| Grid shell | 1340×130 @ (221, 88), `minWidth: auto` | 1340×130, `minWidth: 1340px` | open (diff r9) |
| Created-by cell | 150×33 @ (621, 121), cell text `-` | 150×33 @ (621, 121), cell text `S` `System` | geometry none; **content differs** — task 8 |

This is what the `Measured DOM pair` section above could not settle: the older
`capture-record-index.mjs` selector set resolves the port's *inner* nodes, so it
reported the header checkbox as 28×14 and the head row as `static`. On this pair
both sides resolve the column box, and both read 28×32 (header) and 28×33 (body)
with `position: sticky` on the head row. The 1 px band, the pitch, and the
checkbox hit area are therefore closed on the current build — the residual list
is the 4 rows in `diff-2026-12-03-r9.json`, already anchored in
`rust/UI_PARITY.md`, plus the created-by content difference below.

## Live port chrome (2026-12-03T14:24Z, in-app browser, 793×769, dpr 1)

Port only — no reference half exists for these numbers.

- `.workspace-shell.is-record-band` 793×769 at (0, 0).
- `.app-header` measures **0×0**: the record band hides the global app header, so
  the top band is owned by `.drawer-header` 220×48 (`bb 1px`) on the left and
  `.record-index-header` 420×48 at (233, 0) on the right. The 2026-12-01 port
  capture above shows `.app-header` 1425×**48** visible with the drawer starting at
  y 48, so the two port captures differ in shell layout. The 48-vs-64 reading that
  made this look like a stale bundle is a **cascade answer, now verified in the
  shipping CSS**: `style.css:326` (the line, not 330) declares
  `.record-index-header{…height:64px…}`, and `record-table.css:179`
  `@media (min-width: 769px)` wraps `:184-190`
  `.record-index-header{position:absolute; top:0; left:233px; right:140px; z-index:6;
  height:48px}` — `dist/index.html` loads `style-79d6ad9430f10943.css` at line 80 and
  `record-table-d1fc7682db7e1fb5.css` at line 85, so the later file wins at every
  viewport ≥ 769 px. The 48 is what the current build paints, it agrees with the
  port's own token `--t-app-header-height: 48px`
  (`tokens-light.css:1041`, `tokens-dark.css:1037`), and
  **`style.css:326`'s 64 px cannot paint on desktop at all** — an open dead-rule
  item, not a measurement error. Bundle provenance is in Open task 7.
- `.record-index-toolbar` 560×40 at (233, 48), `.view-picker-trigger` 131.53×24,
  `.record-index-toolbar-actions` 161.91×24 (`column-gap 2px`).
- `.navigation-drawer` 220×769 (`padding-bottom 16px`), `.drawer-tab-switcher`
  220×40 at y 48, `.drawer-nav` 220×36 at y 88 (`padding-top 8px`, `gap 12px`).
- Grid body did not render: `.record-error` 524×40 carrying
  `graphql returned 1 error(s): Token invalid.` and
  `.record-grid-empty-content` 744×44.92 — see `Blockers`. **Superseded at 21:09Z by a
  fresh token mint: the same tab renders one row with no error card, so this line is an
  expired-credential state of the harness, not a port defect** (the port-side behaviour of
  showing `Token invalid.` inline is still Open task 6).

## Live current-build port re-check (measured 2026-12-03T21:09–21:20Z, in-app browser, 793×769 dpr 1)

Instrument: Qoder's built-in browser tab on `http://127.0.0.1:3000/objects/people`,
`automation.evaluateScript` geometry reads. Artifacts (untracked, this pass):
`/tmp/inapp3000.json` (band/toolbar/head/row/footer/shell + per-cell boxes),
`/tmp/inapp3000-deep.json` (row and head children, cell inner chains, computed
styles, `[class*=…]` candidate census), `/tmp/inapp3000-appheader.json`
(`.app-header` + the four CSSOM rules that match it). Auth: a token minted at
21:09:09Z by `rust/tools/perf-mint-token.py` was served to the page from a loopback
relay (`/tmp/token-relay.py`, 127.0.0.1:3999, `Access-Control-Allow-Origin:
http://127.0.0.1:3000`, `Cache-Control: no-store`) and written into
`localStorage`; the relay was stopped at 21:17:24Z and the port verified closed. No
credential appeared in the transcript or in any artifact.

Six headless legs (`capture-record-index.mjs` / `ui-parity-cdp.mjs`) produced no
numbers for this section — see Open task 7's leg history and task 11.

Bundle pin, re-checked rather than inherited: at 21:21:46Z `curl http://127.0.0.1:3000/`
is still **byte-identical** (`cmp` → IDENTICAL) to
`rust/crates/front-app/dist/index.html`, whose mtime is 20:23:06 local = **13:23:06Z**,
with the four chunks cited below stamped 20:21:22 local = **13:21:22Z**. No rebuild
happened between task 7's pin and this section, so the numbers are the same 13:21–13:23Z
bundle, 9 min behind `8cfadf7a` (13:32:20Z). The chunk file *names* are content hashes and
are unchanged, so `style-79d6ad9430f10943.css` / `record-table-d1fc7682db7e1fb5.css` /
`parity-cells-534089ed3b7a8c80.css` / `drawer-tabs-9e4d2ca428f1f78f.css` read here are the
same bytes the line numbers below point into. The server half is still the Dec-2 binary
(task 7), which is why nothing in this section is an API claim.

**The grid body renders on this build.** `rows: 1, skel: 0, err: null`, body text
`All People · 1 Filter Sort Options Name Emails Created by Company Phones Creation
date Job Title Linkedin B Bob Diaz -`. This supersedes the 14:24Z line in
`Live port chrome` that recorded `.record-error` / `Token invalid.` with no rows.

| Element | Port, live (`:3000`, 793×769, dpr 1) | Port, tracked r9 (1440×900, dpr 2) | Reference, tracked r9 |
| --- | --- | --- | --- |
| Header band `.record-index-header` | 420×**48** @ (233, 0), computed `height: 48px`, `display: flex`, `minHeight: 0px` | not in the r9 node set | not in the r9 node set |
| Toolbar `.record-index-toolbar` | 560×**40** @ (233, 48) | `.record-index-toolbar-actions` 161.91×24 @ (1270.09, 55.5) | `s3ydzcz` 161.91×24 @ (1270.09, 55.5) |
| Head row `.record-table-head` | 1340×**33** @ (221, 88), `height: 33px`, `borderBottomWidth: 0px`, `sticky`, `top: 0px`, `zIndex: 10` | 1340×33 @ (221, 88), `sticky` | 1340×33 @ (221, 88), `sticky` |
| Body row 0 `.record-table-row` | 1332×**33** @ (221, 121), `height: 33px`, `border-bottom: 0px none`, `box-sizing: border-box`, `position: absolute`, `top: 0px` | 1332×33 @ (221, 121), `absolute` | 1332×33 @ (221, 121), **`relative`** — still open (diff r9 `row0.position`) |
| Head checkbox cell | 28×**32** @ (233, 88) | 28×32 @ (233, 88), `minWidth 28px` | 28×32 @ (233, 88), `minWidth 28px` |
| Body checkbox cell | 28×**33** @ (233, 121) | 28×33 @ (233, 121), `bb 1px`, `minWidth 28px`, `sticky` | 28×33 @ (233, 121), `bb 1px`, `minWidth 28px`, `sticky` |
| Drag column | head 12×32 @ (221, 88), body 12×33 @ (221, 121) | 12×32 @ (221, 88) | 12×32 @ (221, 88) |
| Field 0 cell | 210×33 @ (261, 121), computed `height: 33px`, `minWidth: 210px`, `borderRightWidth: 1px`, `paddingLeft/Right: 0px`, `fontSize: 13px` | 210×33 @ (261, 121), `bb 1px`, `br 1px` | 210×33 @ (261, 121), `bb 1px`, `br 1px` |
| Cell content / inner | 209×32 @ (261, 121) / 201×32 @ (269, 121) | 209×32 / 201×32 at the same origins | 209×32 / 201×32 at the same origins |
| Field cells 1–7 | 150 wide, all `h: 33` | 150×33 | 150×33 |
| Add-column / last-empty cells | 32×33 @ (1521, 121) / 0×33 @ (1553, 121) | 32×32 / 0×32 @ y 88 (head) | 32×32 / 0×32 @ y 88 (head) |
| Aggregate footer | 1340×**32** @ (221, 186) | 1340×32 @ (221, 186), sticky | 1340×32 @ (221, 186), sticky |
| Grid shell `.record-table` | 1340×**130** @ (221, 88) | 1340×130 @ (221, 88), `minWidth: 1340px` | 1340×130 @ (221, 88), `minWidth: auto` — still open (diff r9 `gridShell.minWidth`) |
| Head column icon `.record-column-icon` | **16×16** @ (269, 96), 8 of them | not in the r9 node set | `.tabler-icon-user` 16×16 (title only) |

All eight body-row field cells measure `h: 33` and the row box is `1332×33` at the
same origin as the tracked r9 pair, so the row-height tier is confirmed on the
current `:3000` build with a *different* server binary and a *different* viewport
than the pair that settled it. The grid widths are fixed tracks
(12 + 28 + 210 + 150×7 + 32 = 1332 of 1340), which is why they are viewport-
independent and comparable across 793 and 1440.

### The created-by cell, chain by chain (this is Open task 8(a))

Live on the current build, cell index 2 (`150×33` @ (621, 121)):

- `.record-table-cell-content` 149×32, `.record-table-cell-display` 149×32,
  `.record-table-cell-inner` 141×32 @ (629, 121)
- `.t-chip` **22×20** @ (629, 127)
- `.t-avatar-root` **14×14** @ (629, 130), text `-`
- `.t-avatar-fallback` **4.63×12** @ (633.69, 131), text `-`
- `.t-chip-label` **0×0** @ (647, 137), text `""`

So the port renders the empty actor as a **chip whose avatar fallback glyph is `-`
and whose label is empty** — the `-` is not a separate null-placeholder renderer
branch. The r9 reference half recorded the same cell as `150×33` with cell text
`-`; the port half recorded `S` `System`. On the live current build the port reads
`-`, matching what the reference rendered. **Open task 8(a) is closed by
measurement.** What remains unread is the reference's own *inner* chain for that
cell (the r9 reference artifact captured the cell node only, no chip/avatar
children for it), and the reference row's `createdByName` value — 8(b), still an
inference from `"createdByName" text DEFAULT 'System'::text` in
`rust/baseline/workspace-schema-2.61.0.sql`.

### The 28×28 premise, retested rather than re-cited

A census over both tracked r9 halves (`nodes[*].rect`, tolerance 0.01) — the script
and its output are the evidence, not the prose:

- nodes with `w == 28`: reference `headCellCheckbox` (28×32), `rowCellCheckbox`
  (28×33); port `headCellCheckbox` (28×32), `rowCellCheckbox` (28×33).
- nodes with `h == 28`: **none on either side**.
- **exact 28×28 boxes: NONE on either side.**
- square boxes ≤ 32, identical sets on both sides: `32` `div`
  (`headCellAddColumn`), `14` `span` (`avatarRoot`), `14` `svg` (`addNewIcon`),
  `16` `svg` (`titleIcon`).

The live current-build probe agrees: the only `[class*=checkbox]` and column boxes
are 28 wide × 32/33 tall, `.record-column-icon` is 16×16, `.t-avatar-root` is 14×14.
There is no 28×28 icon box in a record cell on either side.

### `.app-header` is hidden by rule, and the reference does not reserve that space either

Live: `.app-header` is present with 3 children (`header-brand` "Nudge",
`global-search` button "Search ⌘K", `header-actions") but computes
`display: none`, hence the 0×0 box; `shellClass = "workspace-shell is-record-band"`
and `matchMedia('(min-width: 769px)').matches` is true at innerWidth 793. The CSSOM
walk found exactly four `.app-header` rules, and the winning one is
`drawer-tabs-9e4d2ca428f1f78f.css:105-107` under `@media (min-width: 769px)`:
`.workspace-shell.is-bare-view .app-header, .workspace-shell.is-record-band
.app-header { display: none }` (the other `display: none` lives in
`record-table-d1fc7682db7e1fb5.css:218`'s `@media (max-width: 768px)` and is
inactive here). So 0×0 is the shipped record-band behaviour, not drift.

Corroboration from the tracked pair, which is the part that makes this a parity
statement rather than a source reading: in **both** r9 halves the grid starts at
y **88**, the title row sits at y **15.5 / 16**, and the toolbar buttons at y
**55.5** — i.e. the reference gives the record band the same 88 px above the grid
and shows no global app-header strip pushing content down. The 2026-12-01 port
capture (`.app-header` 1425×48 visible, drawer at y 48) is a different shell layout
and is the older of the two, so it must not be used to argue a regression.

Ceilings for this section: dpr 1 vs the pair's dpr 2 and a 793-wide viewport mean
the band/toolbar **widths** here are clipped by the window (420 px band) and are not
comparable to the reference's; only the y-origin chain (0 / 48 / 88 / 121 / 154 /
186) and the fixed column tracks are. No `:3001` measurement exists in this section.

Line-anchor note for every CSS citation below and in Open task 12: the tracked source
files and the hashed dist chunks have **identical line numbers** for these rules
(`sed -n` verified `assets/record-table.css:170-177` against
`dist/record-table-d1fc7682db7e1fb5.css:170-177`, `assets/parity-cells.css:343-351`
against the dist twin, `assets/drawer-tabs.css:105-107` likewise, and
`assets/style.css:334/:337` against the text quoted in this file). So
`style.css`/`record-table.css`/`parity-cells.css`/`drawer-tabs.css` may be read under
either path.


## The 28 in the record table

There is no 28×28 icon box on either side — measured on the current-build pair,
not inferred: the checkbox column is **28 wide × 33 tall in body rows and
28 × 32 in the header on both sides**, and the only icon boxes inside a cell are
the 14×14 avatar and its 6.58×12 glyph, identical on both sides.

- Reference: `RECORD_TABLE_COLUMN_CHECKBOX_WIDTH = 28`
  (`constants/RecordTableColumnCheckboxWidth.ts:1`) is a **min-width** applied to
  the checkbox column (`RecordTableHeaderCheckboxColumn.tsx:38`), whose height is
  `RECORD_TABLE_ROW_HEIGHT` = 32 (`:25`, `:36`). So the reference's 28 box is
  28 wide × 32 tall **as declared** — and 28×**33** as painted in a body row on both
  sides (measured, r9 pair and the live port re-check agree). Either way it belongs to
  the checkbox, not an icon.
- Reference drag column: `RECORD_TABLE_COLUMN_DRAG_AND_DROP_WIDTH = 12`
  (`constants/RecordTableColumnDragAndDropWidth.ts:1`); add-column button 32
  (`RecordTableColumnAddColumnButtonWidth.ts:1`).
- Port: the same three numbers appear as grid tracks in `record_index.rs:3209`
  `--record-columns: 12px 28px {tracks} 32px minmax(0, 1fr)` — drag 12, checkbox
  28, add-column 32. Matches the reference widths (source).
- Port field icon glyph: `render_icon(definition, 16, …)` at
  `record_index.rs:335` (used by the header at `:1359` and the dashboard widget
  at `dashboard_widget_body.rs:84`) and `render_icon(def, 16, …)` at `:4789` —
  16 px, passed as a numeric argument.
- Port icon wrapper `.record-column-icon` has **no width or height** rule; the
  only declaration is scoped to the header: `style.css:389`
  `.record-table-head .record-column-icon{display:inline-flex;flex:none;
  align-items:center;padding:0}`.
- **Corrected in this pass:** the sentence above used to continue "in body rows the
  wrapper is unstyled, so its box comes from the 28 px track and the 32 px row". There
  is no `.record-column-icon` in a body row to measure: the live page has exactly **8**
  of them, all in the head row (first 16×16 @ (269, 96), `/tmp/inapp3000-deep.json`
  `candidates`), and **every** body-row cell answered `svg: null`
  (`/tmp/inapp3000.json` `cells[].svg`, all 8). The only square boxes inside a body
  cell are the name/created-by chip's `.t-avatar-root` **14×14** and its
  `.t-avatar-fallback` glyph (6.58×12 for "B", 4.63×12 for "-"). So the icon-in-cell
  question resolves to 14×14, and 28 is never an icon box on either side.

## Premise corrections (measured, so a stale ledger is not re-derived)

1. "Port row height is 34, fix it to 33 in `view-fields.constants.ts:27` +
   `main.rs:2903`." Neither anchor exists: there is no `view-fields.constants.ts`
   in the repo and `ROW_HEIGHT` does not appear in any `main.rs`. The only
   row-height sites are `record_index.rs:166` (33) and
   `dashboard_widget_body.rs:37` (33). 34 is not in the tree at `8cfadf7a`.
2. "Reference row height is 33." The reference *constant* is 32
   (`RecordTableRowHeight.ts:1`); 33 is the virtualization **pitch** (32 + the
   1 px border). Quoting 33 as the row height conflates the two tiers.
   Measured on both sides, though, the tiers collapse to one number: the reference
   paints 33 for a body row (r9, and the 2026-12-01 pair at `:104`), and so does the
   port — by a declared `height:33px`, not by `32 + border`. So "33" is correct as a
   painted height on both sides; it is only wrong as a *constant*, and the two sides
   reach it by different mechanisms (see the box-model paragraph above).
3. "The cell icon box is 28×28." 28 is the reference checkbox column **width**
   (`RecordTableColumnCheckboxWidth.ts:1`), and it is a width only — there is no
   28 height in that column: measured 28×32 in the header and 28×33 in a body row
   on both sides (r9). The icons that do sit in a cell are the 14×14 avatar box
   and the 14×14 "Add New" plus, matching on both sides, and a 16×16 title icon.
   The port's 16 px glyph is set at `record_index.rs:335` / `:4789`; no
   `font-size: 18px` exists in `record_index.rs` at all, so the `:2043` / `:2133`
   anchors are stale — those lines are signal declarations. The live current-build
   census in `Live current-build port re-check` confirms it independently: zero nodes
   of height 28 anywhere on the page, and the only 8 `.record-column-icon` elements
   are all in the head row (16×16), so no body cell has an icon box at all.
4. `rust/UI_PARITY.md:461` does not record a row-height claim; the upstream
   `RECORD_TABLE_ROW_HEIGHT = 32` citation is at `rust/UI_PARITY.md:1935`.

## Blockers for the live pixel pair

Reference `:3001` is down and Docker cannot answer:

```
curl http://127.0.0.1:3001/healthz -> 000 (connection refused, v4 and v6)
docker.sock /_ping -> 000
docker.sock /containers/json -> 000
docker ps -> hangs; com.docker.backend pids 2657/2669/2670 alive
```

Restarting Docker takes `infra-db-1` and the lanes' DB-backed servers with it,
so it is the user's call, not an agent's. Until the container answers, no
reference DOM/computed-style/pixel capture is possible.

Port `:3000` **can** be authenticated without a manual login — this pass corrected
the earlier claim that credential entry was a hand-off step. The old probe failed
because `POST /auth/login-token` deserialises `CredentialsInput`
(`rust/crates/server/src/auth/service.rs:33`), which requires `workspaceId`; the
`{email, password}` body produced the 422. Minted 2026-12-03T14:25Z:

```
POST :3022/auth/login-token {email,password,workspaceId} -> 200 loginToken
POST :3022/auth/tokens      {loginToken,workspaceId}     -> 200 accessToken (exp +1799s)
GET  :3000/metadata query { __typename }  Bearer <that token> -> 200, no error
```

The minted token is written to `/tmp/ahv-port-token-3000.json` (never printed) and
consumed by `capture-record-index.mjs` through `INDEX_TOKEN_FILE`, which seeds
localStorage over CDP. Access tokens live 30 minutes, so a capture run has to mint
immediately before it executes. The stale localStorage token in the browser tab is
unrelated and 70 h past `exp`.

## Open tasks

1. ~~Re-run the port leg so the pair is not 2 days stale~~ — superseded: the
   tracked r9 pair (08:50Z, same build family as `main`) already gives the
   current-build numbers for every tier in the header band, row pitch, checkbox
   column, icon box and footer. A `:3000` leg only tells whether the server
   sitting on that port is the same build; it does not add a tier. (A run against
   `:3000` was launched at 14:25Z with
   `INDEX_TARGET=nudge INDEX_ORIGIN=http://127.0.0.1:3000
   INDEX_TOKEN_FILE=/tmp/ahv-port-token-3000.json` and is still inside its wait
   windows; its value is now build pinning, not measurement.)
2. Repeat the identical probe on the reference at
   `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/objects/people` (read-only)
   once Docker is back, and save the pair under `docs/parity/app-header-visual/`.
   The 2026-12-01 reference column already answers the height tiers, so the fresh
   reference leg is needed mainly for the app-header band and for re-pinning the
   pair on the same build as the port.
3. ~~Attribute the 1 px header-band divergence~~ — closed as a premise correction:
   measured 33 = 33. The two residuals this item carried are also closed on the
   r9 pair: the head row is `position: sticky` with `top 0 / z-index 10` on both
   sides (`headSticky` agrees in both files), and the border-owner difference does
   not change the painted band. What remains open from the row-height family is
   `row0` `position: relative` (reference) vs `absolute` (port) and
   `gridShell` `minWidth: auto` vs `1340px` — both already sit in the 4-row
   residual list attributed in `rust/UI_PARITY.md:10335`+; do not re-file them.
4. Decide whether `WIDGET_ROW_HEIGHT` (`dashboard_widget_body.rs:37`) follows the
   record-table tier or the widget-grid tier; it is currently a second hardcoded
   33 with no reference counterpart in this comparison.
5. ~~Open: the port's header checkbox box is 28×14 against the reference's
   28×32~~ — **withdrawn as an instrument artifact.** On the r9 pair the port's
   header checkbox cell measures 28×32 at (233, 88) and its body-row cell 28×33 at
   (233, 121), identical to the reference, with `minWidth: 28px` and
   `position: sticky` on both sides. The 14 came from
   `capture-record-index.mjs:65`, whose nudge selector
   `.record-table-head .cell-checkbox` resolves the inner 14×14 input span
   (`style.css:396`) instead of the column box, and whose `addNewRow` selector
   resolves the label. Any future delta on those two keys from that tool is
   evidence about the tool, not the page.
6. Open: the port renders the record shell with an expired access token and shows
   `graphql returned 1 error(s): Token invalid.` in `.record-error` rather than
   recovering or routing to sign-in. Live DOM evidence at 14:24Z with a token 70 h
   past `exp`. Relates to task #188 (error code through the front-core transport)
   and #185/#219 (expired-token envelope); the reference behaviour under the same
   condition is unmeasured, so this is a candidate, not a verdict.
7. **Answered in this pass — and the obvious answer was wrong, so both halves are
   pinned separately.** A process start time does NOT pin the frontend: assets are
   read from disk, not embedded. (Clock precision: only the timestamps printed by
   `date -u` are exact; the cmp/mtime readings below were taken in the same pass
   between `2026-12-03T14:40:04Z` and `14:49:15Z` but were not stamped individually.)
   - Frontend on `:3000` = **current build**. `curl http://127.0.0.1:3000/` is
     **byte-identical** (`cmp` → IDENTICAL) to
     `rust/crates/front-app/dist/index.html` (mtime 2026-12-03T13:23:xxZ), which
     references `nudge-front-app-f3ba6fbcfa6311fc_bg.wasm` — that file exists in the
     same dist dir and `:3000` serves it (5,722,862 bytes, HTTP 200) — plus 21 hashed
     CSS links whose files are stamped 13:21Z. So the chrome block above reflects a
     bundle built ~13:21–13:23Z, **9–11 min before** the `8cfadf7a` commit
     (13:32:20Z). Whether the tip's last lint-only commits changed the bundle is
     unverified; the tier numbers are current-build within that window.
   - Server on `:3000` = **stale**. pid 21317 started 2026-12-02T23:15:07Z, so any
     API answer read from `:3000` today is a Dec-2 binary (`rust/target/debug/nudge-server`
     on disk was rebuilt 13:07Z and is not what that process is running).
   - The r9 port half cannot be re-taken where it was taken: pid 21825 (`:3142`)
     started 08:49:45Z — six seconds before the r9 stamps, so that pair is internally
     consistent — but today `GET :3142/` returns
     `{"message":"Cannot GET /","error":"Not Found","statusCode":404}`: that server
     no longer has a frontend dist. Quotable tiers stay the tracked r9 pair's.
   - `:3000` capture-leg history, because three failures were harness mechanics and
     only a fourth attempt measures the page. Each cause was read from the artifact
     or log, not assumed:
     1. **b449x975w** (`capture-record-index.mjs`, launched in this pass with a valid
        origin-matched token, unstamped): killed at the background 600 s cap, 0-byte
        log, no artifact. `docs/parity/app-header-visual/` is still an empty
        directory — do not cite it.
     2. **b2rqv1vfc** (`capture-record-index.mjs` again, token minted first with
        `--out /tmp/nudge-token-ab3000b.json`): the wrapper exited 0 while the log
        marker read `CAP_AB3000B_RC=1` / `Error: Timed out waiting for grid cells`
        (`capture-record-index.mjs:172`). Root cause, measured by a standalone CDP
        dump (`/tmp/diag3000.mjs`, `date -u` → **2026-12-03T16:46:15Z**): the rendered
        page was the error card — DOM text `graphql returned 1 error(s): Token has
        expired`, `All people · 0`, and **8 `/metadata` responses all HTTP 200** with
        no 4xx anywhere. A 30-min token minted earlier had expired during turn
        latency, and GraphQL-over-HTTP carries the error inside a 200, so status codes
        cannot reveal it. Mint and capture must be chained in one process.
     3. **b57vkqzcy** (mint + capture chained, `LAUNCH=2026-12-03T16:46:30Z`,
        `MINT_RC=0`): killed at exactly `600000 ms` — passing `timeout: 7200000` on a
        **foreground** Bash call is clamped to the foreground max and the
        moved-to-background command inherits the 600 s default. The long cap needs
        `run_in_background: true` from the start.
     4. **b61scr7j9** (`/tmp/run-rect3000.sh` → `/tmp/rect3000.mjs`, a self-contained
        rect probe that mints its own token, waits on
        `.record-table-row:not(.record-table-skeleton-row) .record-table-cell`, and
        writes `/tmp/rect3000.json` + `.png`): `LAUNCH=2026-12-03T17:07:12Z`, minted
        17:07:12Z, Chrome up 17:07:13Z — then **no further log line for two hours**.
        No `shell mounted`, no `rows present`, no `/tmp/rect3000.json`, no stack
        trace; the wrapper killed it at its `7200000 ms` cap. This one existed because
        `INDEX_PROBE`'s property list has no `height`, so the height evidence must come
        from `getBoundingClientRect()`. Cause unresolved, mechanism now known (task 11).
     5. **bafh0jyyv** (`/tmp/rect3000b.mjs`, every step raced + `/json/version`
        heartbeat): `LAUNCH=19:08:16Z`, minted 19:08:16Z, Chrome up 19:08:17Z, and at
        19:08:47Z the leg reported its own failure instead of hanging —
        `failedStep=goto /welcome`, `STEP_TIMEOUT … 30000ms`, `chromeGone=false`. The
        hardening converted a silent 2-hour stall into a 30-second attributed one. The
        port page itself was healthy the whole time (task 11), so the stall is in the
        awaited `Page.navigate` response, not the render.
     6. **bc49954y0** (`/tmp/rect3000c.mjs`): same measurement, navigation issued from
        the renderer (`setTimeout(() => location.assign(url), 0)`) with `href`/`readyState`
        polling instead of awaiting `Page.navigate`. **Measured outcome: `RECTC_RC=1`,
        `FAILED {"failedStep":"goto-welcome","why":"welcome never committed"}` at
        21:15:50.429Z** — polls 26–39, each 8 s, each `TIMEOUT goto-welcome poll 8000ms`
        (log `/tmp/rect3000c.log`, dump `/tmp/rect3000c.err`). The heartbeats show
        `step=goto-welcome` steadily from 21:13:59Z. Because every poll itself timed out,
        the leg cannot distinguish "the navigation never committed" from "the renderer
        froze after the assign" — it only proves `Runtime.evaluate` stopped answering while
        the step was still `goto-welcome`, which is a **third** failure mode, distinct from
        leg 4's silence and leg 5's missing `Page.navigate` response. It ended the headless
        route: numbers for the current build came from the in-app browser instead (7).
     7. **Qoder's in-app browser tab** (`@qoder-space/in-app-browser` through the Node
        REPL, `automation.evaluateScript`): `durationMs` 109–132 per probe, three captures
        at 21:09–21:20Z, rows rendered, all geometry in
        `Live current-build port re-check`. This is the path the task originally named
        ("dùng cua + in-app-browser"), and on this host it is the only one that currently
        produces DOM numbers.
8. **Cause settled at 14:40Z: this is DATA, not the renderer — and my earlier
   "root names are wrong" note is retracted.**
   - Retracted: `people` **is** a Query root on `:3000`'s `/graphql`. Measured with a
     live token: `__schema.queryType.fields` = **119** roots including `people`,
     `person`, `companies`, `peopleGroupBy`, and
     `query FindManyPeople { people(first: 2) { edges { node { id } } totalCount } }`
     returned `{"id":"bc41a498-…"},"totalCount":1`. Only `/metadata` rejects it
     (`Cannot query field "people" on type "Query"`, and introspection is disabled
     there). So a wire leg needs no document-name archaeology — `query_builder.rs:58`
     builds `FindMany{plural}` over the workspace plane, and the workspace plane is
     `/graphql`.
   - Wire census on the port: the r9 row's creator is
     `createdBy = {source:"MANUAL", workspaceMemberId:null, name:""}`, and
     `workspaceMembers` totals **1** member with `firstName:"" lastName:""`. The
     server gives the cell no actor name to print.
   - Contract check against the read-only upstream: Twenty's own fragment selects the
     same **flat** shape — `createdBy { source workspaceMemberId name context {…} }`
     at `object-record/hooks/__mocks__/personFragments.ts:13-18` — and the port's
     introspected `Actor` is exactly `{source: ActorSourceEnum, workspaceMemberId:
     UUID, name: String, context: ActorContext}`. No `workspaceMember` relation on
     either side, so there is no Actor-shape divergence hiding here.
   - Renderer check: the port already prints the reference's dash. The unit test
     `the_label_identifier_cell_renders_the_avatar_chip_and_the_actor_cell_falls_back`
     (`record_index.rs:5665`) feeds `createdBy = {source:"MANUAL",
     workspaceMemberId:"member-1", name:null}` and asserts `>-<` at
     `record_index.rs:5712`. With no `System` literal anywhere in `front-app/src` or
     `front-ui/src` (grepped), the `S` + `System` in the r9 port half can only have
     come from the `:3142` database holding an actor named `System` at 08:50Z —
     a seed/fixture difference for the same person row, not a port invention.
   - Probe trap worth keeping: an unknown sub-field on the port answers `null`
     instead of failing validation (that is #103's null projection). My first leg
     asked for `workspaceMember { … }` and read `null` — that proved the field does
     not exist on `Actor`, not that a member is empty. Check `__type` before reading
     any port `null` as data.
   - Mechanism found at the DDL level, and it is **not** a port divergence: the
     reference's own workspace dump carries `"createdByName" text DEFAULT
     'System'::text` on **29** tables (`rust/baseline/workspace-schema-2.61.0.sql`,
     lines 1501/1527/1559/1586 …; `grep -c` = 29), and that file's provenance is
     commit `e207e8fd` "Reference baselines from the live 2.61.0 workspace". So an
     INSERT that omits `createdByName` stamps `System` on BOTH sides, so the port's
     08:50Z `:3142` row falling through to the default explains its `S` + `System`.
     The port's current row measures `name: ""` (re-measured in this pass — after
     the 14:49:15Z probe, before the 16:46:15Z diagnostic, not individually stamped —
     over `POST /graphql FindManyPeople`, `totalCount 1`, row `Bob Diaz`), i.e. its
     seeder now supplies the column.
   - What that paragraph does NOT prove, corrected in this pass: *why the reference
     cell showed `-`* is an inference, not a measurement. The reference row's actual
     `createdByName` was never read, and it cannot be read from anything on disk —
     `rust/baseline/workspace-schema-2.61.0.sql` is a **schema-only** dump
     (`grep -c 'COPY public\|COPY ws-\|INSERT INTO'` = **0** data statements), and the
     live reference database is inside the docker VM that is missing, not on the
     parity Postgres: `127.0.0.1:5444` answers (`nc -z` exit 0, same unstamped window)
     but that is the PORT's harness DB (`rust/tools/perf-seed-dataset.py:18`,
     `rust/tools/measure-id-seed-provisioning.py:26`). So the measured facts are: the
     reference DOM cell rendered `-`, the port DOM cell rendered `S` + `System`, the
     port wire says `name: ""` today, and the reference column defaults to `System`.
     The step "the reference's fixture row supplied an explicit empty author name" is
     the most likely reading of those four, not a fifth measurement.
   - ~~Still open: (a) whether `name: ""` renders the same `-` as `name: null`~~ —
     **CLOSED by a live DOM capture** at 21:09–21:20Z on `:3000` (in-app browser,
     `/tmp/inapp3000-deep.json`): the created-by cell is 150×33 @ (621, 121) and renders
     `.t-chip` 22×20 → `.t-avatar-root` 14×14 with fallback text `-` and an
     **empty** `.t-chip-label` (0×0). So `name: ""` reaches the same dash the r9
     reference cell showed, and the dash is the chip's avatar fallback rather than a
     separate null branch. Six headless legs were not the blocker in the end — the
     harness was (task 11).
   - (b) still open: the reference's live `createdBy.name` for the r9 row needs `:3001`,
     re-probed down at 14:40:04Z, 14:49:15Z and 19:07:35Z (`/healthz` curl exit 7 each
     time, docker socket silent at the 3.011 s cap, zero
     `vpnkit`/`com.docker.virtualization`/QEMU processes). A docker VM restart is the
     user's call, and this half cannot be closed by anything on disk.
9. Open, instrument: `diff-2026-12-03-r9.json` compares a node's **`ownText`**
   (direct text only), which fails in both directions on this surface. It missed
   the created-by content difference above (task 8: no text row despite different
   cell contents), and it produced the false positive
   `titleHeading | text | ownText ref="People" port=""` even though both nodes
   measure 63.11×16 @ (233, 15.5/16) with the same rendered label. A cell-content
   parity leg needs descendant text, and the `ownText` leg should be dropped or
   annotated so it cannot be read as a visual divergence.
10. Open, found in this pass (port-internal, no reference leg needed):
    `style.css:326` declares `.record-index-header{… height: 64px …}`, and that
    declaration **cannot paint at any viewport ≥ 769 px** — `record-table.css:179`
    `@media (min-width: 769px)` re-declares the same selector with `height: 48px`
    (`:190`) and its chunk (`record-table-*.css`) is linked after
    `style-*.css` in `dist/index.html` (line 85 vs 80). Verified in the shipping
    dist files, not inferred. Either the 64 px is dead and should be removed, or the
    48 px band is the thing that should carry the `--t-app-header-height` token
    (`tokens-light.css:1041` = 48px) instead of a literal. Which one is correct needs
    the reference's own band height, which is Open task 2.
    Corroboration that 48 is what actually ships: on the r9 pair at 1440×900 the port's
    `headRow` sits at y 88 = 48 (`record-index-header`) + 40
    (`.record-index-toolbar`, `style.css:330` `.view-bar{height:40px}`), and the
    measured `row0` at y 121 = 88 + 33. With 64 the head row would start at y 104.
11. Open, harness (`rust/tools/ui-parity-cdp.mjs`): **a stalled CDP command is a silent
    infinite hang, and the leg cannot tell you which thing died.** Two facts from the
    source, one measured failure mode, one inferred:
    - Code-level (read, not inferred): `openSession` resolves/rejects a request only from
      the socket's `message` handler (`:107-121`); there is no `close`/`error` listener
      that rejects the entries left in `pending`, and the Chrome child is spawned with
      `stdio: 'ignore'` (`:94`). So any command whose response never arrives — or any
      browser death — hangs the caller forever with no output. The `rm` of the profile in
      `close()` (`:282`) only runs on a clean path: **48** leaked
      `/var/folders/…/T/nudge-ui-parity-*` directories totalling **1.86 GiB** (largest
      81,216 KiB) sit in TMPDIR from killed legs, and `pgrep -f "Chrome for Testing"` = 0.
    - **Measured mode (leg 5, `bafh0jyyv`, log `/tmp/rect3000b.log`)**: `step=goto /welcome
      chromeAlive=true` at 19:08:17.088Z → `FAILED {"failedStep":"goto /welcome",
      "why":"STEP_TIMEOUT goto /welcome after 30000ms","chromeGone":false}` at
      19:08:47.094Z. The browser was **alive and serving `/json/version`** for the whole
      step; only `Page.navigate`'s response never came. It is NOT the port and NOT a proxy:
      `GET :3000/welcome` → 200 in 0.001247 s (19:07:35Z), `scutil` proxy state has no
      HTTP/HTTPS proxy (only `*.local`/`169.254/16` bypass entries), `pgrep rustc` = 0 and
      `pgrep cargo` = 0, `memory_pressure -Q` → "System-wide memory free percentage: 51 %"
      (though `vm_stat` Pages free = 4,228 ≈ 66 MiB and swap used 3.70 GiB on 16 GiB RAM).
      Awaiting `Page.navigate` is therefore unsafe on this host even when the page is fine.
    - Leg 4's 2 h silence is most likely the same never-settling-promise shape, but its
      cause is **not proven** — zero surviving Chrome processes is consistent with the
      browser having died *and* with the wrapper's kill having removed it. Recorded as
      unresolved rather than attributed.
    - Bypass used by leg 6 (`bc49954y0`, `/tmp/rect3000c.mjs`): navigation is issued from
      the renderer as `setTimeout(() => location.assign(url), 0)` inside a 20 s race
      (`:32`), then the page is re-read back-to-back as
      `{href: location.href, ready: document.readyState}` with an 8 s race per poll
      (`:41`), while a 10 s heartbeat names the current step (`:23`); `Page.navigate` is
      only tried as an unawaited fallback. The catch path writes `/tmp/rect3000c.err` plus
      a DOM dump. This is a harness workaround in a `/tmp` script; `ui-parity-cdp.mjs`
      itself is untouched because this thread is measurement-only.
    - **Leg 6 shows the bypass is not enough on this host**, so the practical conclusion
      for any future `:3000`/`:3001` DOM leg in this repo is the one the task originally
      named: Qoder's in-app browser tab (109–132 ms per `evaluateScript`, three captures
      this pass, no Chrome-for-Testing child, no profile leak). Before it, the two
      prerequisites that cost this pass four legs: (i) mint the token with
      `--workspace-id` and use it in the same turn — 30-min life, origin-bound; (ii) inject
      it as `localStorage` from a loopback relay bound to the page origin rather than
      pasting it anywhere, and stop the relay when done (`/tmp/token-relay.py`,
      killed 21:17:24Z, port verified closed).

## Open task 12 — found in this pass (port-internal CSS, no reference leg needed)

Two more declarations in the shipping dist cannot paint on desktop, and both sit in the
same family as the 64 px item in Open task 10:

- `style-79d6ad9430f10943.css:334` `.record-table-head, .record-table-row,
  .record-table-add-new, .record-table-aggregates { … height: 32px … }` — for the first
  two selectors this is overridden by
  `record-table-d1fc7682db7e1fb5.css:170-173` `height: 33px` (chunk order: `index.html:85`
  vs `:80`). Measured, not derived: head row computed `33px`, body row computed `33px`.
  The 32 px still paints for `.record-table-add-new` and `.record-table-aggregates`, which
  is why the footer measured 32 on both sides — so the rule is *partly* overridden, not
  dead. A future reader must not conclude from `:334` that the record row is 32.
- `style-79d6ad9430f10943.css:337` `.record-table-row, .record-table-add-new,
  .record-table-aggregates { border-bottom: 1px solid … }` — for `.record-table-row` this
  **cannot paint at ≥769 px**: `parity-cells-534089ed3b7a8c80.css:344-346` inside
  `@media (min-width: 769px)` sets `.record-table-row{border-bottom:0}` and `:348-351`
  moves the rule onto the cells (`> .record-table-cell, > .cell-checkbox`), with
  `record-table.css:175-177` adding `border-right: 1px` per cell. Measured on the live row:
  `borderBottom: "0px none …"`, `borderRightWidth` on the cell `1px`. Cosmetic-equivalent
  on this surface (the separator is drawn either way, at the same y), so this is a
  maintainability item, not a parity delta — but it invalidates the "32 + row border"
  box-model story this file carried until 21:20Z.

No code was changed for either item; both are recorded so whoever owns `style.css` can
fold them.
    - Environment re-pinned at **2026-12-03T19:07:35Z** so leg 4's failure cannot be read
      as a page outage: `GET :3000/welcome` → `WELCOME_HTTP=200` in **0.001247 s**,
      `:3000/healthz` → 200, listener pid **21317** = `/tmp/nudge-target-envelope/debug/nudge-server`,
      `ps -o lstart=` → `Thu Dec 3 06:15:07 2026` local = **2026-12-02T23:15:07Z**, i.e.
      the Dec-2 server pin in task 7 still holds. Reference still down:
      `REF_HEALTHZ=000` (curl rc 7), `DOCKER_HTTP=000` (curl rc 28 at the 3 s cap).
      Disk: `/System/Volumes/Data` 482,797,652 KiB total / 433,768,836 used /
      **24,683,836 KiB avail (≈23.5 GiB, 95 %)** — the free number decays, re-measure
      before authorizing a cargo leg.

