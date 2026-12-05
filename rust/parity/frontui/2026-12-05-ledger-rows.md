
## How to splice this file into `rust/UI_PARITY.md`

Measured against the ledger as published: `origin/main` is `40f29c76` (batch BJ; BH was `69a836f7`) and
the stale claim is still in its `rust/UI_PARITY.md` — `git grep -c 'front-ui-redo' origin/main -- rust/UI_PARITY.md` answers
**2** and `git grep -c '85a68c56' origin/main -- rust/UI_PARITY.md` answers **1**. Nothing below assumes a
splice that has already happened.

Four operations, all in the lane's own region of the ledger (nothing here touches a `GENERATED`
marker pair except operation 1, which replaces prose inside the `ui-parity-diff` block):

| # | operation | ledger location | source section below |
|---|---|---|---|
| 1 | **REPLACE** the five-line bullet claiming a second frontend lane (`feature/front-ui-redo`, `.worktrees/front-ui-redo`, `85a68c56`) — verbatim target and replacement text below | inside the ledger's `ui-parity-diff` generated block, the last bullet of the *Instrument state* list (`origin/main` `rust/UI_PARITY.md:7559`–`:7563`, immediately before the blank line and `## Next block`) | the retraction text is in `rust/parity/frontui/ui-parity-diff.md`, same list |
| 2 | **REPLACE** *The created-by cell … the actor name is trimmed* | the section heading reads `### The created-by cell (front-ui lane, 2026-12-05) — the actor name is trimmed; the two-sided bytes are measured` | *The created-by cell … rendered raw* |
| 3 | **REPLACE** *The motion tier — `GENERATED motion-parity-diff`* (the version whose table reads 11/11/11/21 and whose last paragraph says the build window was closed) | the section ending before *The objects family* | *The motion tier* |
| 4 | **ADD** five sections: *The Tier 3 / Tier 4 census divergences* + *The command menu's ARIA* + *The file-upload and record-permissions plane* + *The name cell opens the full record page* + *The flip proof for the census rows* | after the motion section | those five headings |

**Operation 1, verbatim.** The five lines to delete (`git show origin/main:rust/UI_PARITY.md`, lines
7559–7563) begin `- A second frontend lane exists on another session (` and end `Any fold has to decide
which animation tier is canonical before merging.`. Replace all five with:

> One frontend lane is measured here: `feature/front-ui` (worktree `.worktrees/front-ui`). The lane
> `feature/front-ui-redo`, its worktree, and the commit `85a68c56` **do not exist on this machine**
> (`git cat-file -t 85a68c56` fails), so nothing in this ledger was measured against that tree; the
> motion block above and the tables below are the `feature/front-ui` measurements and are canonical.

The *The caret colour* section below is **already published** in the ledger's `ui-parity-diff` block
(heading *The caret colour (front-ui lane, 2026-12-05) — the Tier 3 census row, closed on a two-sided
capture*), so operation 4 does not add it; it is kept here only so the flip evidence has one home.

Operation 2 matters more than a wording fix: the published section's own table shows the reference at
`[45, 32]` and the port "after this change" at `[45]`. Those are different bytes, so the row it
describes is **not closed by trimming — it is opened by trimming**. Details and the instrument defect
that hid it are in the next section.

### The created-by cell (front-ui lane, 2026-12-05) — the actor name is rendered raw; the two-sided bytes are equal

Two-sided capture under `rust/parity/frontui/created-by/` (`capture-created-by.mjs`; the reference is
read-only at `:3001`, the port on its own instance on `:3093`):

| | created-by cell text | codepoints | length |
|---|---|---|---|
| reference | `- ` (the dash plus the raw name) | `[45, 32]` | 2 |
| port, before this change | `-` (the dash only, the fixture wrote `createdByName = ''`) | `[45]` | 1 |
| port, after this change | `- ` (the dash plus the raw name) | `[45, 32]` | 2 |

The contract is the **raw** name, not the trimmed one, and both halves of it are in the port's own
files: the dash is the avatar's empty-initials fallback
(`rust/crates/front-ui/src/components/avatar.rs:199`) and the space is the chip's label, which is the
actor name exactly as the field carries it (`rust/crates/front-app/src/record_index.rs`, the
`CellContent::Chip` arm). `non_empty_string` (`rust/crates/front-core/src/record_fields.rs:673`)
filters `""` but not `' '`, so the seeded one-space name survives into the DOM.

The fixture half is the published one: `rust/tools/seed-parity-fixture.py` writes
`createdByName = ' '` **and** `createdByWorkspaceMemberId` on both the insert and the
`on conflict do update` branch (the ledger's `db4cd007`), and both workspace schemas in
`nudge_ui_parity` were re-seeded with it before this capture. The port's cell and the reference's
cell now read the same two bytes.

Pins: `a_created_by_cell_renders_the_dash_and_the_raw_actor_name` asserts the cell's **exact**
text (`rendered_text(html) == "- "`, the byte contract, not "no trailing space"), and
`a_created_by_cell_keeps_a_whitespace_only_actor_name_raw` pins the raw name for a whitespace-only
actor. Both bite on the trim; the flip proof is `rust/parity/frontui/created-by/flip-created-by.sh`
(C1 = the trim → `rc 101`; restore → `rc 0`).

**The tier instrument sees this byte too, and it moves the other way from the trim.** On the same
`objects` scenario, the same selector map, both sides, `tolerance: 0`:

| renderer | run | `objects` divergences | actor text legs |
|---|---|---|---|
| trimmed label (`name.trim()`) | `rust/parity/ui-tier/2026-12-05-87b286d0-actor` | **20** | `selectors.rowFirst.text` = `'BBob Diaz- 7 days ago'` (reference) vs `'BBob Diaz-7 days ago'` (port); `selectors.container.children[1].text` the same pair |
| raw label (this tip) | `rust/parity/ui-tier/2026-12-05-fdfffdad-ui` | **18** | both paths **absent** from the difference list |

The set arithmetic is exact: `actor-only = [selectors.container.children[1].text, selectors.rowFirst.text]`,
`new-only = []`. So the trim did not close the created-by row — it **opened two legs on it**, and reverting
to the raw renderer closed them. The dash-only leaf still reads `-` on both sides because the harness trims
a selector's own `text`, which is why the row-level text is the leg that carries the evidence.

**The instrument fix, kept opt-in.** `rust/tools/ui-parity-harness.mjs` now carries a raw-length leg
(`textLen`, the unnormalised `textContent.length`, gated behind `UI_PARITY_TEXT_LEN=1` in
`rust/tools/ui-parity-scenarios.mjs`) so a whitespace byte can no longer be hidden by the harness's own
`trim()`; `rust/parity/frontui/text-len/selftest-text-len.mjs` proves the leg with `node` alone
(`TEXT_LEN_SELFTEST_CHECKS=4 FAILED=0`, `SELFTEST_RC=0`). With the flag on, the same `objects` run on this
tip scores **20**, and the two extra paths are `selectors.container.textLen` (reference 2219 against port
530) and `selectors.container.children[0].textLen` (216 against 422). Those are **not** style verdicts: the
two `container` selectors name different subtrees (the reference's `[id^="record-table-people"]` wraps the
whole app, the port's `.record-table` wraps the grid), so the leg compares unequal nodes. The actor-level
readings it was added for are equal, which is the point — `rowActor.textLen` 2 vs 2, `rowName.textLen` 9 vs
9, `rowFirst.textLen` 21 vs 21 (`rust/parity/ui-tier/2026-12-05-fdfffdad-raw/objects-{reference,nudge}.json`).
The flag therefore stays off by default: turning it on would add two false rows to every published
`objects` count, and 18 (textLen off) is the number the ledger should carry.

**On the non-blank case (the truth table `ref - - - System` / `port - - - SSystem`): the reference's own
renderer puts the initial in front of the raw name, measured on the live reference.**
`rust/parity/frontui/created-by/capture-createdby-cell.mjs` (run by
`rust/parity/frontui/created-by/run-cell-probe.sh`, which starts no build) walks every rendered
`.record-table-cell-display` on the reference and on the port and records the raw `textContent` with its
codepoints. Reference, people grid row 1 and companies grid rows 1–2, against the port's people row 1:

| side | object | name cell | created-by cell |
|---|---|---|---|
| reference | people | `'BBob Diaz'` `[66,66,111,98,32,68,105,97,122]` | `'- '` `[45,32]` |
| reference | companies | `'IInitech'` `[73,73,…]`, `'AAcme Corp'` `[65,65,…]` | `'- '` `[45,32]` (both rows) |
| port | people | `'BBob Diaz'` — identical codepoints | `'- '` `[45,32]` |

So the reference's chip is **initial + raw name**, on every row it renders, and the dash and the initial
occupy the same slot: the avatar falls back to `-` when the initials are empty
(`rust/crates/front-ui/src/components/avatar.rs:199`) and prints the first letter otherwise. That makes
`- ` for a whitespace actor and `SSystem` for a `System` actor the *same* rule, so a renderer that printed
the name alone for a non-blank actor would contradict the reference's measured behaviour and would open a
leg that is equal today (`rowName` `BBob Diaz` = 9 characters on both sides).

The literal cell for a **non-blank created-by on the reference** is still not observable: every row the
reference parity workspace serves carries `createdByName = ' '` (people and companies alike), and the
fixture cannot be changed on a read-only host. What is measured is the component contract above; the
`System` row is therefore recorded as *derived from the reference's own initial+raw-name behaviour*, not as
a two-sided byte, and this lane does not claim a closure it cannot capture.

**Re-measured after the reference's parity data changed (same day, later run).** The reference host was
re-seeded between captures, so the cell probe was run again against the live reference and the port
(`/tmp/fui-cell2/cell2-{reference,port}.json`, `CELL_PROBE_PORT_RC=0`, `run-cell-probe.sh` with an
explicit `PROBE_SCRIPT`): the reference's created-by cell reads `'- '` = `[45, 32]` on **both** people
(`n=8`) and companies (`n=14`), and the port reads the identical `'- '` = `[45, 32]`, while each side's
label chip is initial + raw name (`'BBob Diaz'` = `[66, 66, 111, 98, 32, 68, 105, 97, 122]`,
`'IInitech'` = `[73, 73, 110, 105, 116, 101, 99, 104]`). The port's renderer is the reason
(`record_index.rs:1706`-`:1733`: `<Avatar name>` **plus** `{label}` with `label = name.clone()`), so the
cell is initial + raw name: a NULL/absent creator gives `-` (len 1), a whitespace-only one gives `- `
(len 2), and a literal `System` would give `SSystem` on **both** planes.

**Why the named half cannot be measured, with the census rather than an assertion.** The reference's
parity workspace holds no non-blank creator at all (`person` = 1 row with `createdByName` of length 1;
`company` = 10 rows, 8 NULL and 2 of length 1; `task`/`note`/`opportunity` = 0 rows), and four *other*
reference workspaces do carry non-blank creators (5, 3, 11 and 3 rows) but my parity account has
**0 member rows** in them — reaching them means signing in there, which can provision a membership, and
the reference is read-only. So the `- - - System` table has no capturable witness on this machine: the
`NULL` and blank legs are measured (and equal), the named leg is derived from the port's own code path,
and it is labelled that way in the table above. If the named leg is to be closed, the cheapest route is a
port-side row seeded with a literal creator name (`nudge_ui_parity` is writable) measured against the
reference's chip geometry, not a re-assertion of the table.

### The caret colour (front-ui lane, 2026-12-05) — the Tier 3 census row, closed two-sided

The census (`rust/parity/coverage-census-2026-12-05/app-behavior/focus-cursor/`) measured the
reference's caret as `color(display-p3 0.2 0.2 0.2)` and the port's as `rgb(0, 0, 0)`. The port
carried no `caret-color` declaration at all, so the browser fell back to black. One declaration in
`rust/crates/front-app/assets/style.css` (`input, textarea { caret-color: var(--t-font-color-primary); }`)
puts it on the reference's token (`--t-font-color-primary` is `color(display-p3 0.2 0.2 0.2)` in the
light scheme and `color(display-p3 0.922 0.922 0.922)` in the dark one).

The re-capture of the same page reads the port's caret at `color(display-p3 0.2 0.2 0.2)` — the
reference's value. Evidence: `rust/parity/frontui/caret/caret-{reference,port}.json` (the inputs
array of the created-by capture, taken by the same probe on both sides). Pin:
`the_caret_draws_in_the_reference_primary_font_colour` (`rust/crates/front-app/src/main.rs`); flip
proof `rust/parity/frontui/caret/flip-caret.sh` (C1 = the declaration dropped → `rc 101`; restore →
`rc 0`).

### The motion tier — `GENERATED motion-parity-diff` (front-ui lane, 2026-12-05)

The block is generated by `rust/parity/frontui/motion-diff.py` from the two-sided capture
(`rust/parity/frontui/motion-2026-12-05/frontui-motion-{ref,port}-2026-12-05.json`, taken with
`rust/tools/capture-motion-tokens.mjs`) and lands in
`rust/parity/frontui/motion-2026-12-05/motion-parity-diff.md`.

The largest family is **closed**: the column-header buttons' **background transition** was `0.075s`
on the port against `0.1s` on the reference — one writer, the shared `.t-menu-item` rule at
`rust/crates/front-app/assets/primitives.css:394`, which used `--t-animation-duration-instant`
instead of the port's own `--t-clickable-element-background-transition` (`background 0.1s ease`).
The declaration is changed, the bundle rebuilt and the port leg re-captured: the port's
`.t-menu-item` rows read `0.1s` and the 28-row `motion-transitionDuration` family is gone from all
four people surfaces. The tier's totals moved with it — `/objects/people` 11 → 4,
`:command-menu` 11 → 4, `:row-hover` 11 → 4, `:side-panel` 21 → 14, `/settings` 1 → 1, `welcome`
PASS 0 → 0 — 45 divergence rows across 13 captures down to 27.

The 45 token reads are **cosmetic** (`.15` against `0.15`: the same seconds, a different literal —
the reference's stylesheet is minified without leading zeros). The animated-node-tag family (the
reference's header cells are `div`s, the port's are `button`s after the grip-focusability change),
the port's extra animated nodes, the `Probes` label collision and the duplicated `Options` control
are recorded, not fixed.

**`:tooltip` was the tier's last `NOT_MEASURED` marker and it is now measured on both sides.** The
hover selector (`rust/tools/capture-motion-tokens.mjs`) only ever matched the reference, so the port
produced a `:tooltip` capture and the reference produced none. With an icon-only-button rule plus a
width fallback and a 2 s hover settle, the re-run (`rust/parity/frontui/motion-2026-12-05-tooltip/`,
13:24Z, `CAPTURE_TOTALS reference_surfaces=6 port_surfaces=6 shared=6`, `TOOLTIP_PORT_RC=0`,
`TOOLTIP_REF_RC=0`, `TOOLTIP_DIFF_RC=0`) yields no `motion-surface-missing` row in either direction
and 4 rows on `:tooltip` — the same four families as the base leg. That is the finding: **hovering the
icon button adds zero animated nodes on either side.** Both sides' `:tooltip` capture is a fingerprint
repeat of its own `/objects/people` base (`intra-side repeats=['reference:/objects/people,
/objects/people:tooltip', 'port:/objects/people,/objects/people:row-hover,/objects/people:command-menu,
/objects/people:tooltip']`), so neither the reference nor the port animates a tooltip into existence
here, and the `:tooltip` numbers must not be read as a tooltip's motion being compared.

Two cautions on that artifact. Its totals are **31 rows over 6 surfaces** and are not comparable to
the 27 above, which count 13 captures over three routes — this run covers `/objects/people` and
`welcome` only, and the newly measured `:tooltip` leg contributes 4 of the 31. And `welcome` reads
`DIFF 1` here where the full run had it `PASS_DISTINCT`: the port's welcome page in this boot lists
different buttons (`port-only: A, Welcome, API Test.`), a capture-context difference from the fresh
`SKIP_MIGRATIONS=true` boot rather than a code divergence, so the welcome row stays where the full run
put it. The first attempt at this leg is kept in the same directory and is **not** evidence: the port
rode a 74-minute-old token, its index rendered `div#record-grid-empty` ("Something went wrong"), and it
lost `:row-hover` and `:side-panel` (`port_surfaces=4`). The leg script now mints its own token
(`TOKEN_MINTED=1`), stamps `PORT_INDEX_HEALTH=healthy|empty_state` and exits 3 on the error page.

### The objects family (front-ui lane, 2026-12-05) — still open

`rust/parity/ui-tier/2026-12-05-87b286d0-before/objects-diff.json` and
`.../after/objects-diff.json`, with the two-sided pairs `objects-{reference,nudge}.json` and the
PNGs beside them. The surface is **not** scored as style rows yet: the node census alone separates
the two sides (the reference's grid carries 1667 DOM nodes against the port's 658), so the
difference list has to be split into real style deltas and DOM-shape deltas before any of them can
close a row.

### The Tier 3 / Tier 4 census divergences (front-ui lane, 2026-12-05)

The `GENERATED coverage-census` block in `rust/UI_PARITY.md` (the coordinator's, merged from
`origin/main`) lists nine concrete divergences. **Three are now closed by this lane** — the created-by
cell's blank actor (the named case is derived, see above), the caret colour and the command menu's ARIA
(the last closed on a live opened menu on both sides). The name-cell row is **half** closed: the port
reaches the reference's record route, but the live click shows the two sides encode it differently
(last table row below). The rest, with why each stays open:

| divergence | port site | why it stays open |
|---|---|---|
| name cell: the reference overlays the record, the port replaces the page | `rust/crates/front-app/src/record_index.rs`, the `record_show_path` call in the name-cell click | measured on this tip: reference pathname `/objects/people` with `?panel=%2Fobject%2Fperson%2F<uuid>` and title `All People - People`; port pathname `/object/person/<uuid>` and title `Bob Diaz - Person`. The census read the inner path, so the port matches that and not the reference's URL shape. Choosing between `?panel=` and the port's route-addressed panel is the open decision |
| create-record toolbar button | `rust/crates/front-app/src/record_index.rs:1812`, `:5236` | the reference has no `Add New` button (the census: `hasAddNewButton: false`, `openDialogs: 0`) and creates through the command menu and an inline empty row; the port's command menu already carries a `create:{object}` command (`command_menu.rs:346`), but the port's visible affordance is a labelled button that opens a dialog. Closing the row means shipping the reference's inline row form, not deleting a working path |
| `/home` empty title | `rust/crates/front-app/src/pages/utility.rs:78` | the port's `/home` is a redirect gate (`data-route-gate="home"`), and the census never captured the reference's `/home` — its reference list holds `/workflows`, `/agents`, `/chat`, `/inbox` and two settings routes, so the reference's home surface is unmeasured. Matching it needs that measurement first |
| `/settings/communications` falls through to Profile | `rust/crates/front-app/src/settings.rs:103`-`:116`, the rule at `rust/crates/front-core/src/access_context.rs:313` | the slug parses (`communications` is `SettingsSection::Communication`) and the section component exists (`settings.rs:492`), so the frontend rule is the reference's; the section is hidden by `PermissionFlag::ConnectedAccounts`, and the server grants that flag to **no role** — `CONNECTED_ACCOUNTS` appears only in the vocabulary list (`rust/crates/server/src/permissions/model.rs:38`), never in a role's flags. The gap is the server's role flags, not the route |
| `/settings/communications` slug vs the reference's `/settings/emails` | `rust/crates/front-core/src/access_context.rs:214` | the slug table is in `front-core/`, outside this lane's ownership |
| pixel comparison | — | the census's viewport did not attach; DOM + computed-style + rects were used instead |

### The command menu's ARIA (front-ui lane, 2026-12-05) — the census row, closed two-sided

The census measured the reference's command-menu tree with `role: null` and `aria: null` on every node
(`rust/parity/coverage-census-2026-12-05/app-behavior/command-menu/ref-tree.json`): the reference's
results are plain buttons, with no `role=listbox`, no `role=option` and no selection state. The port
emitted all three (`command_menu.rs:1243` carried `role="listbox" aria-label="Commands and records"`,
and every item carried `role="option"` plus `aria-selected`).

The port now emits none of them: the results container keeps only its id, and the items keep their
button semantics (the selection is the `command-menu-item selected` class ✓). Pin
`the_command_menu_carries_no_listbox_or_option_roles` (`rust/crates/front-app/src/main.rs`); flip
`rust/parity/frontui/census-flip.sh` C2 (the `role="option"` put back → the pin goes red; restore →
green).

**The reference side of the row is now a live browser measurement, not only a census tree read.**
`rust/parity/frontui/command-menu-aria/capture-opened-and-structure.mjs` signs into each side, clicks the
drawer's `aria-label="Search"` trigger with a **trusted** CDP mouse event (the synthetic `node.click()`
and a `KeyboardEvent` did not open either surface) and counts the list-semantics attributes while the menu
is open:

| leg, menu open | reference (`opened-reference.json`) | port (`opened-port.json`) |
|---|---|---|
| `[role="listbox"]` | 0 | 0 |
| `[role="option"]` | 0 | 0 |
| `[aria-selected]` | 0 | 0 |
| `[role="dialog"]` | 0 | 0 |
| search field | `INPUT`, `aria-label="Search"`, `placeholder="Type anything..."` | `INPUT`, `aria-label="Search"`, `placeholder="Type anything..."` |
| created-by cell / name cell | `'- '` `[45,32]` / `'BBob Diaz'` | `'- '` `[45,32]` / `'BBob Diaz'` |

The "before" of this row is a source read, not a probe run: the attributes the port used to emit are the
three lines removed in `git show fe0f1b8f -- rust/crates/front-app/src/command_menu.rs`
(`role="listbox" aria-label="Commands and records"`, `role="option"`, and the per-item
`aria-selected=move || …`), and C2 of the flip script puts one of them back and goes red. What the probe
above measures is that the port's opened tree now carries none of them and matches the reference's opened
tree. Screenshots of both opened states sit beside the JSON, and the earlier
`aria-{port,reference}.json` pair (from `capture-command-menu-aria.mjs`) is kept as the attempt whose
reference leg could not open the menu with synthetic events.

### The file-upload and record-permissions plane (front-ui lane, 2026-12-05)

The reference serves `createFileUpload`, `completeFileUpload` and `recordPermissions` on `/metadata`
only, while the port's frontend callers rode the core plane (`Endpoint::Core` → `/graphql`). The port's
own metadata plane already answers all three (`rust/crates/server/src/metadata/api/service.rs:2364`
and `:13675`), so the callers moved:

- `rust/crates/front-core/src/file_upload.rs:244`/`:256` (`create_upload_request_options`,
  `complete_upload_request_options`) → `Endpoint::Metadata`
- `rust/crates/front-app/src/record_merge.rs:228` (`record_permissions_request_options`) →
  `Endpoint::Metadata`

Pins: the two `file_upload.rs` tests now assert `Endpoint::Metadata` ✓ and
`the_record_permissions_query_rides_the_metadata_plane` asserts the record-permissions call ✓. Flip
`rust/parity/frontui/census-flip.sh` C1 (both callers put back on the core plane → the pins go red;
restore → green) — **run 2026-12-05, `FLIP_DONE`, leg rcs below**.

### The name cell opens the full record page (front-ui lane, 2026-12-05)

The census measured the reference's **name-cell click** as a full-page navigation: the URL became
`/object/person/bc41a498-9c3b-44b2-bc38-755f698b0eb0` with the title `Bob Diaz - Person` and **no**
aside (`rust/parity/coverage-census-2026-12-05/app-behavior/side-panel/ref.json`: `panels: []`,
`fieldRows: 0`). The port opened its route-addressed side panel instead
(`side-panel/port.json`: `dialogRecordDetails: true`, a resizer, an expand control and 7 field rows).

The port's name cell now navigates to the reference's route (`/object/{singular}/{id}`, the port's own
full-page route) and stops the click there, while the rest of the row keeps opening the panel — the
reference's own panel trigger is not the name cell. Pin `the_name_cell_opens_the_full_record_page_like_the_reference`
(`record_show_path`, `rust/crates/front-app/src/record_index.rs`); the two-sided capture is the port's
own page after the change.

**A live two-sided click on this tip narrows that claim, and it has to be recorded as a still-open shape
difference.** Clicking the first name cell on each side (`capture-command-menu-aria.mjs` → `nameCell.after`
in `aria-{port,reference}.json`):

| after the name-cell click | reference | port |
|---|---|---|
| `location.pathname` | `/objects/people` (the index stays mounted) | `/object/person/bc41a498-…` |
| full URL | `/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…` | `/object/person/bc41a498-…` |
| `document.title` | `All People - People` | `Bob Diaz - Person` |

The record route the census read (`/object/person/<uuid>`) is the same target the reference now encodes
inside its `panel=` parameter, so the port matches the census's **inner path** but not the reference's URL
**shape**: the reference overlays the record in a drawer whose route lives in the query string, the port
replaces the pathname. The probe's `sidePanel` leg reads `0` on both sides and does **not** prove absence —
its selector is `aside.record-side-panel, [role="dialog"][aria-label="Record details"]`, which the port's
own panel does not currently match either, so that leg is a selector miss rather than a measurement. The
fix for the remaining half of the row is a lane decision between the reference's `?panel=` contract and the
port's route-addressed panel, and it is filed open below.

**The shape the port would have to build, worked out from its own code.** The reference's target is
already the port's route: `record_show_path` gives `/object/{singular}/{id}`
(`rust/crates/front-app/src/record_index.rs:1767`), and the port already has an overlay encoder —
`panel_overlay_route(list_route, record_route)` (`side_panel.rs:197`) — which the **row** click uses via
`on_row_activate` (`record_index.rs:3634`). Two things stop the name cell from riding it: the name cell
calls `on_show` (whose handler at `record_index.rs:3631` navigates to the bare path) instead of
`on_activate`, and the decoder
`parse_panel_overlay` (`side_panel.rs:201`) accepts only `(Some("objects"), Some(plural), Some(id), None)`,
so an encoded `/object/person/<uuid>` parses to `None` and the panel would render nothing. Closing the
row therefore means: route the name cell through the overlay **and** teach the decoder the singular
`object/<singular>/<id>` arm, resolving singular → plural for the record fetch — no such helper exists in
`front-app`/`front-core` today (grep empty), so it needs one from the metadata store the panel already
holds. Left undone deliberately: it is a behaviour change on a shared route surface with its own overlay
pin (`side_panel.rs:1107` `the_panel_opens_as_an_overlay_query_on_the_list_route`, whose
`parse_panel_overlay` legs are `:1114`, `:1119`, `:1124`), it needs a `trunk` rebuild plus a live
two-sided click to prove, and it is not part of the block this batch was asked for.

### The flip proof for the census rows (front-ui lane, 2026-12-05)

`sh rust/parity/frontui/census-flip.sh` run on this tip (`FLIP_JOBS=1`, `CARGO_TARGET_DIR=/tmp/nudge-target-front-ui`,
log `rust/parity/frontui/census-flip.log`, one log per leg in `rust/parity/frontui/`):

| leg | change | rc | pin that went red |
|---|---|---|---|
| base | nothing | `BASE_RC=0` | — (4 legs green) |
| C1 | both upload callers + the record-permissions carrier back on `Endpoint::Core` | `C1_RC=101` | `completion_uses_the_existing_graphql_mutation_payload`, `create_upload_uses_the_existing_graphql_mutation_payload` (`C1-core.log`, 8 passed / 2 failed), `the_record_permissions_query_rides_the_metadata_plane` (`C1-merge.log`) |
| C1 restore | snapshot restored (`cmp -s` clean) | `C1_RESTORE_RC=0` | — |
| C2 | `role="option"` put back on the command-menu items | `C2_RC=101` | `the_command_menu_carries_no_listbox_or_option_roles` (`C2-menu.log`) |
| C2 restore | snapshot restored | `C2_RESTORE_RC=0` | — |
| C3 | `/object/{singular}/{id}` → `/records/{singular}/{id}` | `C3_RC=101` | `the_name_cell_opens_the_full_record_page_like_the_reference` (`C3-show.log`) |
| C3 restore | snapshot restored | `C3_RESTORE_RC=0` | — |

Each flip reddens **only** its own pin: in the C1 leg the menu and show pins still read `1 passed; 0
failed`, in C2 the core/merge/show pins read green, in C3 the core/menu/merge pins read green. The suite
ends `FLIP_DONE every census leg went red and restored green` with `CENSUS_FLIP_EXIT=0`, and
`git status` after the run shows no `.rs` difference — the tree the pins pass on is the tree that gets
pushed.

### The CC-11 / CC-12 / CC-13 row operations (front-ui lane, 2026-12-06)

All three rows were re-probed with one un-cut selector on both surfaces before anything was edited. The
measurements and the refuted claims are in `ui-parity-diff.md` (section "CC-11 / CC-12 / CC-13 re-measured
with one un-cut selector"); what the ledger itself should say:

| row | census wording | measured state | ledger operation |
|---|---|---|---|
| CC-12 | port toast `z-index 2147483647` vs reference `10002` | the toaster is **equal** — both compute `10002` (`style.css:158` sheet rule vs `2026-12-05-5acc3433-ui/toast-reference.json` inline `style="z-index: 10002;"`). The divergence was the token: port `--t-last-layer-z-index: 2147483647` vs reference `2147480000`, live on `:root` and in both served sheets | **CLOSE as a token row, not a toast row.** The token moves to `2147480000` in `front-ui/src/tokens/generated.rs` (both schemes) and all six derived sheets; pinned by `tokens::tests::the_last_layer_token_matches_the_value_the_reference_serves`, both arms flip-proven red (`flip-last-layer-token.sh`, `rc=101` ×2, census `173 filtered out`, restores byte-identical) |
| CC-11 | port attaches `cell-drag` to 4 handles; reference lacks `…-gater-for-drag-scroll` | handles are **equal in population** (`columnDragDropClass 3 == 3`, grips `8 == 8`, `[data-dnd-sortable-handle] 7 == 7`); the surviving deltas are the class hook (`cell-drag 3 vs 0`) and an **inert** wrapper (`gater-for-drag-select 0 vs 1`, every computed value at its initial). The census's spellings were wrong: 3 not 4, `-drag-select` not `-drag-scroll` | **KEEP OPEN, narrowed** to those two nodes. No fix is warranted for the wrapper: the instrument cannot observe it, and adding a `<div>` that changes no computed value would be a capture-shaped change, not parity |
| CC-13 | port `121 focusable / 61 negative` vs reference `35 / 5`; kebab `tabindex=null` vs `0` | magnitudes refuted: `71 / 30 / 19(zero)` vs `52 / 3 / 44(zero)`; the tabindex-attribute leg closed earlier this session (`button[tabindex=0] 7 == 7`) | **KEEP OPEN, magnitude corrected.** The mechanism is the port's eagerly-mounted menu DOM (24 `button[tabindex=-1][role=menuitem]` + 6 `[role=menuitemradio]` present where the reference mounts none), not tabindex values |
| new (this round) | — | `draggableAttr` `0` port vs `2` reference on `/objects/people`, and the port's `.record-column-drag-clone` (`record-table.css:395`) sits at the int32 ceiling with **no measured reference counterpart** (the reference's single `2147483647` is `.react-datepicker__portal`) | **OPEN a row** for the HTML5 `draggable` attribute, naming its subject correctly: the reference's two draggable
nodes are both `navigation-drawer-item  ssah544` — **nav-drawer reordering**, not the table. The reference's
column handles carry no `draggable` at all (`header-cell record-table-column-drag-and-drop`,
`table-cell record-table-column-drag-and-drop`, `record-table-column-drag-and-drop`), so this is not a CC-11
sub-row. Record the clone's stack level as an unverified port choice now that the token no longer ties with it |

One instrument lesson belongs with these rows: after this round, `10002` must not be grepped as a z-index
literal in the reference's CSS. It occurs there exactly once and it is a colour
(`--t-color-transparent-brown1:#91110002`). Every stacked-surface claim needs either a mounted-node capture
or the sheet rule plus its inline override — a substring count in a stylesheet is neither.


### The CC-4 … CC-9 row operations (front-ui lane, 2026-12-06)

All six rows came from the coverage census, where each was one scalar read on one side. Every one was
re-probed with the same direct selector on both surfaces before anything was edited
(`parity/frontui/cc4-9/probe-semantic-legs.sh` → `sem-{port,reference}.json`, scored side by side by
`parity/frontui/cc4-9/score-semantics.py`). Full measurements: `ui-parity-diff.md`, section
"CC-4..CC-9 re-measured two-sided on the current tip".

| row | census wording | measured state | ledger operation |
|---|---|---|---|
| CC-4 | port emits `role=listbox` / `role=option` | the roles were already gone; the live deltas were three combobox attributes on the input (`aria-activedescendant`, `aria-autocomplete`, `aria-controls`) against the reference's `aria-label class data-focus-ring data-testid data-variant id placeholder value`, and four `div.command-menu-section[role=group][aria-label=<section>]` wrappers that the reference does not have — its `aside.s1kdkk32` subtree (n=113) exposes `{"button":7,"div":34,"input":1,"path":21,"span":41,"svg":9}`, **no group role** | **CLOSED for menu semantics.** Input attributes dropped, flip-proven (`f5`/`f6`/`f7` `rc=101`); section group roles dropped and the pin's fifth arm flip-proven (`g5-section-group-role-back` `rc=101`). The reference's per-button `aria-disabled=false` (6 nodes) was measured and **not** copied: absent and `false` are the same state to AT, so adding it chases the capture, not the tree. The record-index toolbar's `34` `menu`/`menuitem`/`menuitemradio` nodes (reference: `0`), and the same trigger-shape class inside the menu (`button.command-menu-filter[aria-label=…]` vs the reference's unnamed `div[role=button][aria-haspopup=dialog]`), move out to **CC-26** |
| CC-5 | port opens an in-page dialog, reference navigates to the record page | **the URL protocol is already identical** — both write `?panel=%2Fobject%2Fperson%2F<uuid>` on `/objects/people`; the reference opens only from the name cell (`row-centre`: url unchanged, `+54` els; `third-cell`: `+0`), the port opened from all three (`dialogs 0→1` each) | **CLOSE as a trigger row, split the rest.** Row-click activation removed (`record_index.rs:2548`), pinned by `a_row_click_does_not_open_the_record_panel`, three arms each flip-proven (`g2`/`g3`/`g4` `rc=101`). Panel `role=dialog` semantics → **CC-27**; the reference's `<a href="/object/person/<id>?viewId=…">` name cell → **CC-28**. Pin renamed with the refactor it forced: `panel_routes_keep_plural_and_record_ids` → `panel_history_navigates_to_the_record_route_it_was_opened_with` (`side_panel.rs:1309`), and `parse_panel_overlay` now returns a `PanelTarget` so a singular panel value decodes instead of falling through — both new arms (`the_reference_spells_the_panel_value_with_the_record_route`, `either_object_spelling_resolves_the_panel_record`) flip-proven (`f10`, `f11` `rc=101`) |
| CC-6 | reference has no toolbar Add-New button | refuted: both sides render 4 "Add New" nodes at `y=154/162` (`paird-port.json` `button.record-table-add-new`, `paird-reference.json` `div.sr6iurn`/`div.s1q977n`/`span.s1heixcv`). Surviving delta is the element type, and the port's own toolbar has no Add-New either | **CEILING for the behaviour half, OPEN for the element half.** What the reference's Add New *does* is un-capturable: clicking it persists an empty person row on a read-only reference host (the api-surface battery already wrote 4 people that way). No click-result artifact exists for the reference side by design |
| CC-7 | port caret `rgb(0,0,0)` vs reference `color(display-p3 0.2 0.2 0.2)` | those two numbers were never the same element. On the current bundle `caret == color` holds for every measured field on **both** sides: menu input `0.922==0.922`, profile text inputs `0.506==0.506`, file input `0.922`, switch checkboxes `rgb(255,255,255)` | **CLOSED, premise corrected.** The port's rule is now `input, textarea { caret-color: currentColor }` (`style.css:58`) — the previous `var(--t-font-color-primary)` made the caret diverge from the element's own text colour on disabled fields. The pin here (`the_caret_draws_in_the_reference_primary_font_colour`, `main.rs`) **supersedes**: renamed to `the_caret_follows_the_text_colour_the_reference_computes` (`main.rs:199`), asserting both the `currentColor` rule and the absence of the token rule; re-proven with `parity/frontui/caret/flip-caret.sh` (`BASE_RC=0`, `C1_RC=101` declaration dropped, `C2_RC=101` token restored, both restores `rc=0`, `FLIP_DONE`) |
| CC-8 | `/home` renders with an empty document title | refuted — the port's title was `'People'`. The reference's rule is `{view} - {object}` with a collapse case when the view is named after the object: port `'People'` vs reference `'All People - People'` / `'All Probes - Probes'` | **CLOSED.** `record_index_document_title` (`record_index.rs:1780`) wired at the page's `PageTitle` (`:4879`); four contract cases plus the wiring arm, flip-proven `f1`/`f1b`/`g1`. The port's extra `H1.settings-page-title` / `H1 People` where the reference has **no `h1`** on the same routes moves to **CC-29** |
| CC-9 | `/settings/communications` falls through to Profile; the reference serves this at `/settings/emails` | the reference serves `/settings/communications` (its `/settings/emails` answers the reference's own not-found card); the port fell through because the section was gated on `PermissionFlag::ConnectedAccounts`, which the reference account does not hold (`cc4-9/perm-flags-compare.py`) | **CLOSED.** Gate removed (`access_context.rs:311-316`), slug + ungated-render + nav-membership asserted in `settings::tests::the_communication_section_needs_no_connected_accounts_flag`; flips `f8` (flag restored) and `f9` (slug singular) both `rc=101` |

New rows this round: **CC-26** toolbar menu roles vs the reference's `div[role=button][aria-haspopup]`;
**CC-27** record surface `role=dialog`+`aria-modal`+`aria-label="Record details"` (`side_panel.rs:704`,
`:1058-1060`, `dialogs=1`) vs the reference's `dialogs=0` with only `Resize side panel` / `Expand record` /
`Close side panel`; **CC-28** no record anchor anywhere in the port index; **CC-29** settings/index `h1`
presence; **CC-30** `/home` resolves to `/objects/people` on the port vs `/objects/probes?viewId=a95ab180-…`
on the reference — recorded, not scored, because the default view is workspace data and the fix belongs in
the fixture, not the client.

Two instrument lessons belong with these rows. (1) An `include_str!` pin over the file it lives in cannot
grep a whole-file `contains` literal: the needle occurred twice — once at the call site, once inside the
test's own `assert!` — so the arm was permanently satisfied and its flip reported `bite=NO`
(`f2-title-callsite`) while the code was actually correct. Region-slicing to the page builder made the same
flip bite. (2) A flip must keep the needle contiguous: inserting `.clone()` between `on_activate` and
`.run(` produced a green leg that proved nothing (`f3`), because the pin greps `on_activate.run`.
(3) A parity leg answers `rc=0` with an empty shell when its **token** has expired — the port token lives
about half an hour, and the leg that ran 15 minutes after minting produced `matches=0` for every row
selector, `elCount=250`, `view-picker` count `· 0` and a `div.record-error[role=alert]`, while the artifact
and the exit code were clean. `probe-semantic-legs.sh` now refuses to open a browser unless
`GET /rest/people?limit=1` with that token returns a row (`PREFLIGHT|port|rows=<n>`), because the port half
of a "no divergence" claim is worthless if the port never loaded its data.
