
## How to splice this file into `rust/UI_PARITY.md`

Measured against the ledger as published: `origin/main` is `40f29c76` (batch BJ; BH was `69a836f7`) and
the stale claim is still in its `rust/UI_PARITY.md` — `git grep -c 'front-ui-redo' origin/main -- rust/UI_PARITY.md` answers
**2** and `git grep -c '85a68c56' origin/main -- rust/UI_PARITY.md` answers **1**. Nothing below assumes a
splice that has already happened.

Four operations, all in the lane's own region of the ledger (nothing here touches a `GENERATED`
marker pair except operation 1, which replaces prose inside the `ui-parity-diff` block):

| # | operation | ledger location | source section below |
| --- | --- | --- | --- |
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

|  | created-by cell text | codepoints | length |
| --- | --- | --- | --- |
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
| --- | --- | --- | --- |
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
| --- | --- | --- | --- |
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
| --- | --- | --- |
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
| --- | --- | --- |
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
| --- | --- | --- |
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
| --- | --- | --- | --- |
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
| --- | --- | --- | --- |
| census CC-12 | port toast `z-index 2147483647` vs reference `10002` | the toaster is **equal** — both compute `10002` (`style.css:158` sheet rule vs `2026-12-05-5acc3433-ui/toast-reference.json` inline `style="z-index: 10002;"`). The divergence was the token: port `--t-last-layer-z-index: 2147483647` vs reference `2147480000`, live on `:root` and in both served sheets | **CLOSE as a token row, not a toast row.** The token moves to `2147480000` in `front-ui/src/tokens/generated.rs` (both schemes) and all six derived sheets; pinned by `tokens::tests::the_last_layer_token_matches_the_value_the_reference_serves`, both arms flip-proven red (`flip-last-layer-token.sh`, `rc=101` ×2, census `173 filtered out`, restores byte-identical) |
| census CC-11 | port attaches `cell-drag` to 4 handles; reference lacks `…-gater-for-drag-scroll` | handles are **equal in population** (`columnDragDropClass 3 == 3`, grips `8 == 8`, `[data-dnd-sortable-handle] 7 == 7`); the surviving deltas are the class hook (`cell-drag 3 vs 0`) and an **inert** wrapper (`gater-for-drag-select 0 vs 1`, every computed value at its initial). The census's spellings were wrong: 3 not 4, `-drag-select` not `-drag-scroll` | **KEEP OPEN, narrowed** to those two nodes. No fix is warranted for the wrapper: the instrument cannot observe it, and adding a `<div>` that changes no computed value would be a capture-shaped change, not parity |
| census CC-13 | port `121 focusable / 61 negative` vs reference `35 / 5`; kebab `tabindex=null` vs `0` | magnitudes refuted: `71 / 30 / 19(zero)` vs `52 / 3 / 44(zero)`; the tabindex-attribute leg closed earlier this session (`button[tabindex=0] 7 == 7`) | **KEEP OPEN, magnitude corrected.** The mechanism is the port's eagerly-mounted menu DOM (24 `button[tabindex=-1][role=menuitem]` + 6 `[role=menuitemradio]` present where the reference mounts none), not tabindex values |
| new (this round) | — | `draggableAttr` `0` port vs `2` reference on `/objects/people`, and the port's `.record-column-drag-clone` (`record-table.css:395`) sits at the int32 ceiling with **no measured reference counterpart** (the reference's single `2147483647` is `.react-datepicker__portal`) | **OPEN a row** for the HTML5 `draggable` attribute, naming its subject correctly: the reference's two draggable |
nodes are both `navigation-drawer-item  ssah544` — **nav-drawer reordering**, not the table. The reference's
column handles carry no `draggable` at all (`header-cell record-table-column-drag-and-drop`,
`table-cell record-table-column-drag-and-drop`, `record-table-column-drag-and-drop`), so this is not a CC-11
sub-row. Record the clone's stack level as an unverified port choice now that the token no longer ties with it |

**Counted re-measure, 11:03Z (`dragfocus10` pair, carried as FU-9).** The gate walk in
`drag-handle/probe-drag-and-focus.mjs:154` now covers every focusable instead of only the nodes carrying an
explicit tabindex, which is what makes the blocked residue countable at all: the previous reading attributed
34 of the port's 39 blocked nodes and left 5 unnamed. On `/objects/people` the port is 74 focusables /
**35 reachable** / 39 blocked — **32 behind an ancestor `div[role=menu][hidden][inert]`** plus 7
`css-invisible` — and the reference is 52 / **51 reachable** / 1 blocked with **0** behind any
`[hidden]`/`[inert]` ancestor. The route the same pair covers on the reference (`/settings/profile`,
1357 / 1356 / 1, again 0 behind `[hidden]`/`[inert]`) is recorded in FU-11.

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
| --- | --- | --- | --- |
| census CC-4 | port emits `role=listbox` / `role=option` | the roles were already gone; the live deltas were three combobox attributes on the input (`aria-activedescendant`, `aria-autocomplete`, `aria-controls`) against the reference's `aria-label class data-focus-ring data-testid data-variant id placeholder value`, and four `div.command-menu-section[role=group][aria-label=<section>]` wrappers that the reference does not have — its `aside.s1kdkk32` subtree (n=113) exposes `{"button":7,"div":34,"input":1,"path":21,"span":41,"svg":9}`, **no group role** | **CLOSED for menu semantics.** Input attributes dropped, flip-proven (`f5`/`f6`/`f7` `rc=101`); section group roles dropped and the pin's fifth arm flip-proven (`g5-section-group-role-back` `rc=101`). The reference's per-button `aria-disabled=false` (6 nodes) was measured and **not** copied: absent and `false` are the same state to AT, so adding it chases the capture, not the tree. The record-index toolbar's `34` `menu`/`menuitem`/`menuitemradio` nodes (reference: `0`), and the same trigger-shape class inside the menu (`button.command-menu-filter[aria-label=…]` vs the reference's unnamed `div[role=button][aria-haspopup=dialog]`), move out to **CC-26** |
| census CC-5 | port opens an in-page dialog, reference navigates to the record page | **the URL protocol is already identical** — both write `?panel=%2Fobject%2Fperson%2F<uuid>` on `/objects/people`; the reference opens only from the name cell (`row-centre`: url unchanged, `+54` els; `third-cell`: `+0`), the port opened from all three (`dialogs 0→1` each) | **CLOSE as a trigger row, split the rest.** Row-click activation removed (`record_index.rs:2548`), pinned by `a_row_click_does_not_open_the_record_panel`, three arms each flip-proven (`g2`/`g3`/`g4` `rc=101`). Panel `role=dialog` semantics → **CC-27**; the reference's `<a href="/object/person/<id>?viewId=…">` name cell → **CC-28**. Pin renamed with the refactor it forced: `panel_routes_keep_plural_and_record_ids` → `panel_history_navigates_to_the_record_route_it_was_opened_with` (`side_panel.rs:1309`), and `parse_panel_overlay` now returns a `PanelTarget` so a singular panel value decodes instead of falling through — both new arms (`the_reference_spells_the_panel_value_with_the_record_route`, `either_object_spelling_resolves_the_panel_record`) flip-proven (`f10`, `f11` `rc=101`) |
| census CC-6 | reference has no toolbar Add-New button | refuted: both sides render 4 "Add New" nodes at `y=154/162` (`paird-port.json` `button.record-table-add-new`, `paird-reference.json` `div.sr6iurn`/`div.s1q977n`/`span.s1heixcv`). Surviving delta is the element type, and the port's own toolbar has no Add-New either | **CEILING for the behaviour half, OPEN for the element half.** What the reference's Add New *does* is un-capturable: clicking it persists an empty person row on a read-only reference host (the api-surface battery already wrote 4 people that way). No click-result artifact exists for the reference side by design |
| census CC-7 | port caret `rgb(0,0,0)` vs reference `color(display-p3 0.2 0.2 0.2)` | those two numbers were never the same element. On the current bundle `caret == color` holds for every measured field on **both** sides: menu input `0.922==0.922`, profile text inputs `0.506==0.506`, file input `0.922`, switch checkboxes `rgb(255,255,255)` | **CLOSED, premise corrected.** The port's rule is now `input, textarea { caret-color: currentColor }` (`style.css:58`) — the previous `var(--t-font-color-primary)` made the caret diverge from the element's own text colour on disabled fields. The pin here (`the_caret_draws_in_the_reference_primary_font_colour`, `main.rs`) **supersedes**: renamed to `the_caret_follows_the_text_colour_the_reference_computes` (`main.rs:199`), asserting both the `currentColor` rule and the absence of the token rule; re-proven with `parity/frontui/caret/flip-caret.sh` (`BASE_RC=0`, `C1_RC=101` declaration dropped, `C2_RC=101` token restored, both restores `rc=0`, `FLIP_DONE`) |
| census CC-8 | `/home` renders with an empty document title | refuted — the port's title was `'People'`. The reference's rule is `{view} - {object}` with a collapse case when the view is named after the object: port `'People'` vs reference `'All People - People'` / `'All Probes - Probes'` | **CLOSED.** `record_index_document_title` (`record_index.rs:1780`) wired at the page's `PageTitle` (`:4879`); four contract cases plus the wiring arm, flip-proven `f1`/`f1b`/`g1`. The port's extra `H1.settings-page-title` / `H1 People` where the reference has **no `h1`** on the same routes moves to **CC-29** |
| census CC-9 | `/settings/communications` falls through to Profile; the reference serves this at `/settings/emails` | the reference serves `/settings/communications` (its `/settings/emails` answers the reference's own not-found card); the port fell through because the section was gated on `PermissionFlag::ConnectedAccounts`, which the reference account does not hold (`cc4-9/perm-flags-compare.py`) | **CLOSED.** Gate removed (`access_context.rs:311-316`), slug + ungated-render + nav-membership asserted in `settings::tests::the_communication_section_needs_no_connected_accounts_flag`; flips `f8` (flag restored) and `f9` (slug singular) both `rc=101` |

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

## FU- rows — this tier in census row grammar (front-ui lane, 2026-12-06)

Converted from the headings above and in `ui-parity-diff.md` at the coordinator's request (UI-1), so the
`GENERATED front-ui-rows` block becomes countable. Measured basis, from the tracked instrument
`rust/parity/frontui/block-state-tally.py` and its output
`rust/parity/frontui/block-state-tally-2026-12-06.log`:

| block | lines | table rows | **state rows** | CLOSED | OPEN | CEILING | prose tokens |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `ui-parity-diff` | 1482 | 186 | **0** | 0 | 0 | 0 | 1 |
| `front-ui-rows` | 355 | 42 | **0** | 0 | 0 | 0 | 0 |
| `motion-parity-diff` | 31 | 7 | **0** | 0 | 0 | 0 | 0 |
| `api-surface-diff` | 60 | 21 | **0** | 0 | 0 | 0 | 0 |
| `coverage-census-rows` | 388 | 79 | **28** | 1 | 19 +4 evidence | 4 | 40 |
| `coordinator-rows` | 7 | 5 | **0** | 0 | 0 | 0 | 3 |

Those six lines are `origin/main` = `316c2363`. The same instrument on the coordinator's **local** `main`
tip `28edd11f` (the UI-1 filing, **not pushed** — `git merge-base --is-ancestor 28edd11f origin/main` answers
no) reads `coverage-census-rows` 443 lines / 93 table rows / **27 state rows** (CLOSED 4, OPEN 16,
OPEN-EVIDENCE 3, CEILING 4) and `coordinator-rows` 77 lines / **0 state rows** (15 prose tokens) — UI-1 is
itself a heading, not a row. This section's own
count, from the same script pointed at this file (`LEDGER_PATH=rust/parity/frontui/2026-12-05-ledger-rows.md
python3 rust/parity/frontui/block-state-tally.py WORKTREE`, output in the log): **28 state rows** —
CLOSED 12, OPEN 14, CEILING 2 — of which 26 are `FU-1`…`FU-26` and 2 are the halves split off their parents
(`FU-3b`, `FU-20b`).

Two rules this section follows. (a) **`rows` = how many state-marked rows in `origin/main` score the item
today**, measured by that script, never inferred — every row below reads `0`, which is the UI-1 finding in
numbers: this lane's tier is documented in prose and scored by nothing. (b) An anchor is written only after
`grep`/`Read` resolved it on the lane tip `f7828aba`, with the rev named, because the census anchors lag
merges (`record_index.rs:1808` in main's CC-11 row is the `cell-drag` tag site; on this tip that node is at
`:1850`/`:2399`/`:2565`/`:2651`).

**An instrument bug caught while producing this table, recorded so nobody files it as a finding.** The first
version of `block-state-tally.py` compiled its row pattern without `re.MULTILINE`, so `^` matched only the
first line of each block and every block reported `STATE_ROWS=0` — including `coverage-census-rows`, whose 28
real state rows are the reason UI-1 says that block is the only one tracking state. The corrected regex is
what the log above contains. The lesson is the general one: a zero from a filter is not a zero from the data.

**Id collision, filed against my own earlier text.** The sections above and the spliced `ui-parity-diff`
block split CC-5 into "CC-27" and "CC-28" and open CC-26/CC-29/CC-30. `origin/main` already carries
**CC-26** (CLOSED — GraphQL `/metadata` enum-label layer, 0 divergences), **CC-27** (OPEN-EVIDENCE — GraphQL
field-shape across 480 shared types) and **CC-28** (OPEN — six GraphQL spec meta types), all in the
meta-converge tier. Those three ids are therefore **taken**; CC-29 and CC-30 do not exist on main.
Everything this lane splits or opens is renumbered `FU-` below; the CC- numbers are kept only as
cross-references, and the spliced prose in `ui-parity-diff.md` is corrected forward here rather than amended
in `f7828aba`.

| ID | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FU-1 | CLOSED | CC-4 — command-menu list semantics: `role=group` section wrappers + `aria-activedescendant`/`aria-autocomplete`/`aria-controls` on the search input | `sem-reference.json`: 0 `role=group` nodes in the menu subtree, 0 combobox attributes | pre-fix 4 group nodes (`Results`/`Create`/`Objects`/`Workspace`) + 3 combobox attrs; post-fix `sem-port.json`: **0 and 0** | `rust/crates/front-app/src/command_menu.rs` (section roles + input attrs removed); pins in `rust/crates/front-app/src/main.rs`; flips `rust/parity/frontui/cc4-9/flip-cc4-9-pins.py` legs `f5`/`f6`/`f7`/`g5` all `rc=101` | 0 |
| FU-2 | CLOSED | CC-5 (trigger half) — the port opened the record from **any** cell, not from the name cell | row-centre and third-cell clicks: url unchanged, `dialogs 0→0` | pre-fix `dialogs 0→1` + a panel url on both legs; post-fix `panel=no`, `els 658→658`, `dialogs 0→0` | `rust/crates/front-app/src/record_index.rs:2548` (activation out of the row click); pin `record_index.rs:7371` `a_row_click_does_not_open_the_record_panel` (three arms, flips `g2`/`g3`/`g4` `bite=yes rc=101`) | 0 |
| FU-3 | CEILING | CC-6 — create-record affordance is a `<button>` on the port, a `div` chain on the reference; what the reference's affordance *does* cannot be measured. The element-type half of this row is not closed by the ceiling — it is carried as FU-3b below the table | `div.sr6iurn`/`div.s1q977n` "Add New" `y=154`, `span.s1heixcv` `y=162`, no `button`, no `role` (`cc4-9/paird-reference.json`) | `button.record-table-add-new` "Add New" `y=154`, `div.record-table-add-new-cell`, `span.record-table-add-new-label` `y=162` (`cc4-9/paird-port.json`) | `rust/crates/front-app/src/record_index.rs:1855` (the button), rule at `:6785`. **Measured reason for the ceiling:** clicking the reference's Add New persists an empty person row, and `twenty-ref` is read-only — the api-surface battery already wrote 4 people that way, so no click-result artifact exists for the reference half by design | 0 |
| FU-4 | CLOSED | CC-7 — caret colour | `caret == color` on every measured field: `0.506` profile inputs, `0.922` command-menu input, white checkboxes | same rule after the change; was `var(--t-font-color-primary)`, which resolved a caret the reference never shows | `rust/crates/front-app/assets/style.css:58` (`input, textarea { caret-color: currentColor }`); instrument `rust/parity/frontui/caret/flip-caret.sh`, captures `caret/caret-{port,reference}.json` | 0 |
| FU-5 | CLOSED | CC-8 — document title rule on the record index | `'All Probes - Probes'` (`{view} - {object}`, with the collapse case) | pre-fix `'People'` (`sem1-port.json`), post-fix `'All People - People'` (`sem-port.json`, `pages['/home'].body.documentTitle`) | `record_index.rs:1780` `record_index_document_title`, pushed at `:4879`; pin `the_record_index_title_names_the_view_and_the_object` (flip `f2` `bite=NO` before region-scoping → `g1 bite=yes rc=101` after) | 0 |
| FU-6 | CLOSED | CC-9 — `/settings/communications` fell through to Profile; the census also had the route wrong | serves `/settings/communications` (NOT `/settings/emails`), ungated: the account's `currentUserWorkspace.permissionFlags` has no `CONNECTED_ACCOUNTS` entry and every messaging client-config boolean is false | post-fix: route serves, the reference's five sections render in the reference's order (`Channels, Sync, Blocklist, Tracking, Unsubscribe`) | `rust/crates/front-core/src/access_context.rs:303` (`access_rule`), ungated arm at `:317`, justification comment `:313`–`:316` — **correction:** the text published in `f7828aba` cites `:311-316`, which lands two lines early on this tip; pins `settings.rs:3655`, `:3722`; flips `f8-comm-flag`, `f9-comm-slug` `rc=101`; capture `cc4-9/perm-flags-compare.py` | 0 |
| FU-7 | OPEN | Class-hook half only. CC-11 — the port's `cell-drag` class hook, and the reference's drag-select gate node | `dragfocus8-reference.json` (2026-12-06T01:55:11Z): `cell-drag` **class 0 / attribute 0**, `draggable` **property true on 0 nodes**, `[aria-roledescription="draggable"]` grips **8** (7 in the header, 1 row grip), `[data-dnd-sortable-handle]` **7**, `columnDragDropClass` **3**, gate node `gaterDragSelect` **1** (every computed value initial) | `dragfocus9-port.json` (01:56:33Z, equal shape: `anyHeaderCell` 12 == 12, one rendered row each): `cell-drag` **class 3 / attribute 0**, `draggable` property true **0**, grips **8**, handles **7**, `columnDragDropClass` **3**, gate **0** — the affordance population is equal, so the census's "5 vs 14 handles" stays refuted | `record_index.rs:1850`/`:2399`/`:2565`/`:2651` (the four tag sites), grips `:1609`/`:2582`, pins `:6524`, `:6592`. **Why it stays open without a fix:** the gate node is a styled-components name that exists only at the reference's runtime (grep `gater` across `rust/crates` = 0 hits) and changes no computed value, so adding a wrapper would be a capture-shaped change, not parity. The `cell-drag` class is a real DOM delta (3 vs 0, one per rendered cell-wrapper) and is the part a later batch can close | 0 |
| FU-8 | CLOSED | As a token row. CC-12 — toast stacking order | toaster `z-index 10002`; `--t-last-layer-z-index: 2147480000` | toaster `10002` (identical), token was `2147483647` → now `2147480000` | `rust/crates/front-app/assets/style.css:158`; token `rust/crates/front-ui/src/tokens/generated.rs:80` and `:1086`, sheets `front-ui/theme/generated/tokens-light.css:74` / `-dark.css:74`; pins `front-app/src/main.rs:415`–`:421` (`the_toast_layer_carries_the_reference_stack_and_icon_layout`, asserts the last-layer form is **absent** from the toaster) and `front-ui/src/tokens/tests.rs:451`/`:462`/`:467`; flips `rust/parity/frontui/flip-last-layer-token.sh` `rc=101` ×2, restores byte-identical | 0 |
| FU-9 | OPEN | CC-13, counted. Where the tab stops actually are on `/objects/people`: the port has **fewer** reachable stops than the reference, and its blocked nodes sit behind an inert ancestor rather than adding tab stops — the census wording was inverted | `dragfocus10-reference.json` (11:03:31Z): **52** focusables, **51 reachable**, **1 blocked** = **0 behind an ancestor `[hidden]`/`[inert]`** + **1** `css-invisible` (a hashed `input`); `neg 3`, all reachable; reachable by region `table-header 26`, `table-body 12`, `document-other 11`, `nav-rail 2` | `dragfocus10-port.json` (11:03:17Z, bundle `nudge-front-app-c579f3ff348dd1d8`): **74** focusables, **35 reachable**, **39 blocked** = **32 behind an ancestor `div[role=menu][hidden][inert]`** + **7** `css-invisible` (`a.header-logo`, `button.global-search`, `button.app-icon-button`, `button.app-icon-button.theme-toggle`, `button.user-avatar`, 2 `mobile-nav-button`); `neg 30`, **0 reachable**; reachable by region `nav-rail 14`, `table-header 9`, `table-body 7`, `main-other 4`, `page-header 1`, and `menu 0 reachable / 32 present` | instrument `rust/parity/frontui/drag-handle/probe-drag-and-focus.mjs:154` (the gate walk now covers every focusable, not only explicit-tabindex nodes), scorer `dragfocus10-score.log:6-20` (the `REASON` and `GATE` prefixed lines) and `:27-32` (`REGIONDIFF`). **Verdict: OPEN with the corrected premise.** The decisive, data-independent number is the gate split — **32 of the port's 39 blocked nodes are unreachable menu DOM, 0 on the reference**. The reachable gap decomposes as `table-header −17`, `table-body −5`, reference-only `document-other −11`, port-only `main-other +4` / `page-header +1`, chrome folded `+1` = **−16 == 35 − 51**. The table legs are row-count dependent: this capture's port fixture renders 2 person rows (`cells 75`, `rowGrips 4`) where the 1-row pair `dragfocus9-port`/`dragfocus8-reference` read `cells 39`/`rowGrips 2` and **−20 == 31 − 51**, so `table-body` moved −8 → −5 with the fixture, not with the code. The parked unmount refactor `/tmp/fui-cc13-unmount.patch` changes no reachable count and stays unapplied | 0 |
| FU-10 | OPEN | The header half, with the missing node classes named. The 17-tab-stop header gap: the reference puts a tabbable node on every column control, the port only on the grips | `reachableTabindexTally` `div[tabindex=0][role=button]` **26**, `span[tabindex=0]` **8** (the hashed `span.s1ahrbok` column controls), `span[tabindex=0][role=checkbox]` **2** (select-all + row), `div[tabindex=0][role=separator]` **1**, `button[tabindex=0]` **7** | `div[tabindex=0][role=button]` **9**, `span[tabindex=0]` **0**, no `[role=checkbox]` tabbable node (the port's select-all is `input[type=checkbox]` with no tabindex), no `[role=separator]`, `button[tabindex=0]` **5**; `gripRoledescription 8` == **8** and `anyHeaderCell 12` == **12** | `record_index.rs:1602` (`class="record-header-title"`, the only tabbable header control the port emits) + the header-cell composition around it; pins `record_index.rs:6507`/`:6529` and the CSS rules `:6601`/`:6605`. The gap is composition, not the menu tier, and it is now named per node class rather than as a total. **Re-checked on the `dragfocus10` pair (11:03Z):** the reference's header tallies reproduce exactly (`div[tabindex=0][role=button] 26`, `span[tabindex=0] 8`, `span[tabindex=0][role=checkbox] 2`, `div[tabindex=0][role=separator] 1`, `button[tabindex=0] 7`) and the port still emits `span[tabindex=0] 0`, no tabbable `[role=checkbox]`, no `[role=separator]`; the port's `div[tabindex=0][role=button]` read **10** instead of 9 because its fixture now renders 2 rows, and its grip count tracked that (9 vs the reference's unchanged 8), while `anyHeaderCell 12 == 12` and `dndHandles 7 == 7` still hold | 0 |
| FU-11 | OPEN | Needs a section-level census before it is scopeable. The `/settings/profile` focus census is not comparable at all: the reference's profile page is two orders of magnitude larger | `dragfocus8-reference.json`: `focusables 1339`, `reachable 1338`, `tabindex 1321`, of which `button[tabindex=0]` **1313**; reachable by region `document-other 1324`, `nav-rail 14`; `neg 1` (reachable) | `dragfocus9-port.json`: `focusables 43`, `reachable 36`, `tabindex 4`; reachable by region `nav-rail 12`, `settings-content 24`; `menu 0`, `neg 0` | `rust/crates/front-app/src/settings.rs:427` (the port's settings page shell). **Why no fix is scoped from this number:** the reference's 1313 tabbable buttons are one hashed-class family the region classifier cannot name (its samples read `button` plus `_button_1tycy_1` …), so the row currently says "the reference exposes ~1.3k tab stops here and the port exposes 36" without saying which section carries them. A section-level split of the reference page (by its own DOM landmarks, not by class) is the next step, and it is instrument work, not product work. Earlier readings of the same leg: 1333/1332 then 1338/1337 then **1357/1356** (`dragfocus10-reference.json`, `button[tabindex=0]` **1332** of `explicitTabindex 1339`) — the magnitude is stable across four captures but the exact count drifts by tens as the reference page's own list content changes, so the row is a census, not a pin. **The gate split for this route is counted too:** port 44 focusables / 37 reachable / 7 blocked, **0** behind an ancestor `[hidden]`/`[inert]` (all 7 are `css-invisible`, the same header set named in FU-9); reference 1357 / 1356 / 1 blocked, **0** behind `[hidden]`/`[inert]` | 0 |
| FU-12 | OPEN | Behaviour equal, serialization divergent. HTML5 `draggable` attribute is never emitted by the port | `draggable` **attribute present 2** on `/objects/people` — both `a.navigation-drawer-item`, each `draggable="false"` — and **11** on `/settings/profile`; the IDL **property** is `false` on every node, `propTrue 0` | `0` and `0` attributes on the same two routes; `propTrue 0`, `attrTrue 0`, `propTrueNoAttr 0` | capture pair `dragfocus9-port.json` / `dragfocus8-reference.json`, tally lines the `DRAGPROPS` tally lines in `dragfocus9-score.log`. **Named correctly:** this is **nav-drawer / profile reordering**, not the table — the reference's column handles carry no `draggable` at all (`cellDragAttrNodes 0` on both sides). Since `propTrue` is 0 on both sides the two surfaces behave identically; what differs is that the reference writes the enumerated default into the DOM, which an instrument that reads the property cannot see and one that reads `hasAttribute` can | 0 |
| FU-13 | OPEN | `.record-column-drag-clone` sits at the int32 ceiling with no measured reference counterpart | the reference's only `2147483647` is `.react-datepicker__portal` | `rust/crates/front-app/assets/record-table.css:395` clones at `2147483647` | unverified port choice, recorded so a later token change cannot silently move it | 0 |
| FU-14 | OPEN | CC-26 — record-index toolbar menus use different semantics | toolbar trigger is `div[role=button][aria-haspopup=true][aria-controls]`, 0 menu-role nodes until opened | 34 `menu`/`menuitem`/`menuitemradio` nodes under `div.t-menu-root` while closed (unreachable, see FU-9) | `rust/crates/front-ui/src/components/menu.rs:424` (item role), `:469` (root role); `record_index.rs` toolbar + `view_picker` | 0 |
| FU-15 | OPEN | CC-27 — record-surface semantics on a name-cell click | `dialogs 0`, labels `Resize side panel` / `Expand record` / `Close side panel` only | `aside[role=dialog][aria-modal=true][aria-label="Record details"]`, `dialogs 1`; `recordAria` still lists `Select record <uuid>` where the reference lists `[]` | `rust/crates/front-app/src/side_panel.rs:704`, `:1058`–`:1060`; capture `rust/parity/frontui/cc4-9/sem-{port,reference}.json` | 0 |
| FU-16 | OPEN | CC-28 — the record name is not an anchor | `<a href="/object/person/<id>?viewId=<uuid>" class="_chip_i928o_1">` | `div.record-table-cell-inner` with a click handler, no anchor anywhere in the index | `record_index.rs:1767` `record_show_path`; the overlay encoder/decoder pair `side_panel.rs:197` / `:201` (the decoder rejects the singular `object/<singular>/<id>` arm, so the overlay path is not reachable from the name cell without a singular→plural helper; grep for one in `front-app`/`front-core` is empty) | 0 |
| FU-17 | OPEN | CC-29 — heading structure: the port emits an `h1` the reference does not | `h1 = []` on `/settings/profile` (headings start at `H2 … Picture`) and on the record index | `H1.settings-page-title` on every settings page, `H1` on the record index | `rust/crates/front-app/src/settings.rs:427`; capture `cc4-9/sem-{port,reference}.json` | 0 |
| FU-18 | CLOSED | Premise correction, and the port half is already landed. CC-14 — "the reference `/settings/workflows` renders, the port has no route": the premise was a node count, not a section, and the port's real defect was a **redirect** | **does not serve it**: `ref-settings-workflows` / `ref2-settings-workflows` read 1142 `<` nodes / 589 element tags / 2256 chars of innerText / 0 h1-h3 / URL unchanged — byte-identical to that side's own unknown-slug control `ref-settings-zz-not-a-section`; control `/settings/profile` reads 1197 / 613 / 4000 / 6 headings (a real page) | pre-fix: the URL was rewritten to the first permitted section. Post-fix (`dce62690`, an ancestor of this tip): 539 / 245 / 335 / 0 with the URL unchanged, i.e. the port's own not-found card, identical to its control apart from the workspace brand in the drawer chrome (`Diag HQ` vs `Aggregate Parity` — the two port runs signed into different parity workspaces, recorded so that 9-char text delta is not read as a divergence) | `rust/crates/front-app/src/settings.rs:104` (`resolve_settings_section` → `Option<SettingsSection>`), `:350` (the `unresolvable_leaf` closure), `:504` (the `unresolvable_leaf()` branch rendering `NotFoundPage()`); pins `a_denied_or_unknown_leaf_resolves_to_no_section_and_bare_settings_to_the_first_allowed` (`:3809`) and `an_unresolved_settings_leaf_renders_the_not_found_card` (`:3845`), both flip-proven `rc=101` and restored `rc=0` at `dce62690`; captures `rust/parity/frontui/settings-sections/` (`run-ref-settings-sections.sh`, `run-ref-unknown-slugs.sh`, scorer `score-slugs.py`) | 0 — main (`316c2363`) still reads `OPEN` on the `n2277` count; the coordinator's local `28edd11f` already carries this row as CLOSED with these same numbers, which this lane re-measured independently |
| FU-19 | CLOSED | Premise correction. CC-15 — same class for `/settings/ai-templates` | `ref2-settings-ai-templates` = the reference's fallback body (1142 / 589 / 2256, 0 headings, URL unchanged) — measured-equal to FU-18's workflows leg, so the reference has no AiTemplates screen either | `port-settings-ai-templates` 539 / 245 / 335 / 0, URL unchanged — the same fallback contract as the port's unknown-slug control | same branch and pins: `settings.rs:504`, `:3809`, `:3845`; captures `settings-sections/{port,ref2}-settings-ai-templates.json`; `/settings/emails` is the same card (unlisted slug), measured in the same round. **No frontend work is implied:** adding a Workflows/AiTemplates `SettingsSection` would make the port serve a surface the reference does not | 0 — same as FU-18 (OPEN on `316c2363`, CLOSED at `28edd11f`) |
| FU-20 | CLOSED | Blank case. CC-1 / census "created-by cell" — the actor name must render raw, not trimmed. The non-blank named case is carried as FU-20b | `'- '` = codepoints `[45, 32]` on people (n=8) and companies (n=14) | `- ` after the raw-name change; `-` before it (the fixture had written `createdByName = ''`) | `record_index.rs:7063` `a_created_by_cell_keeps_a_whitespace_only_actor_name_raw`, `:7099` `a_created_by_cell_renders_the_dash_and_the_raw_actor_name` (`rendered_text == "- "` asserted at `:7126`), avatar fallback `front-ui/src/components/avatar.rs:199`, filter `front-core/src/record_fields.rs:673`; captures `created-by/cell-{port,reference}.json`, `created-by-{port,reference}.json`; flip `created-by/flip-created-by.sh` (C1 trim → `rc 101`, restore → `rc 0`). **Open half:** the non-blank named creator is unobservable in the parity workspace (every member row returns a blank name), so the named leg is **derived**, not measured | 0 |
| FU-21 | CLOSED | command-menu ARIA roles (`listbox`/`option`/`aria-selected`) | open menu: `[role=listbox] 0`, `[role=option] 0`, `[aria-selected] 0`, `[role=dialog] 0` | same four zeros on the rebuilt bundle | pin `the_command_menu_carries_no_listbox_or_option_roles` (`front-app/src/main.rs`); flip `rust/parity/frontui/census-flip.sh` C2 (`C2_RC=101`, restore `C2_RESTORE_RC=0`); captures `command-menu-aria/opened-{port,reference}.json` — the earlier `aria-{port,reference}.json` pair is kept as the attempt whose reference leg could not open the menu with synthetic events | 0 |
| FU-22 | CLOSED | file-upload + record-permissions ride the wrong GraphQL plane | `createFileUpload`/`completeFileUpload`/`recordPermissions` served on `/metadata` only | both callers moved to `Endpoint::Metadata` | `rust/crates/front-core/src/file_upload.rs:244`, `:256`; `rust/crates/front-app/src/record_merge.rs:228`; flip `census-flip.sh` C1 (`C1_RC=101`, `C1_RESTORE_RC=0`, logs `C1-core.log`, `C1-merge.log`) | 0 (the plane itself is scored by `api-surface-diff` rows, which carry no state markers either) |
| FU-23 | OPEN | name-cell URL **shape** — the census read the inner path, so the port matched that and not the reference's encoding | pathname `/objects/people` with `?panel=%2Fobject%2Fperson%2F<uuid>`, title `All People - People` | pathname `/object/person/<uuid>`, title `Bob Diaz - Person` | `record_index.rs:1767`, `:2487`; `side_panel.rs:197`/`:201`, overlay pin `side_panel.rs:1107` (legs `:1114`, `:1119`, `:1124`); captures `command-menu-aria/aria-{port,reference}.json` (`nameCell.after`). Needs a lane decision between the `?panel=` contract and the route-addressed panel | 0 |
| FU-24 | OPEN | objects-family difference list conflates style deltas with DOM-shape deltas | the reference grid carries 1667 DOM nodes (vs the port's 658), so node-count legs dominate the diff | 658 | `rust/parity/ui-tier/2026-12-05-87b286d0-before/objects-diff.json` and `.../after/objects-diff.json` with the two-sided pairs beside them; raw-vs-trimmed leg arithmetic (20 → 18) recorded in the created-by section | 0 — the `ui-parity-diff` block's 186 table rows carry no state markers, which is UI-1 itself |
| FU-25 | CLOSED | `/home` empty title (the Tier 3 census wording) | title set on the same route | not empty — `'People'` pre-fix, `'All People - People'` post-fix | same anchors as FU-5; `/home` itself measures as a redirect gate (`data-route-gate="home"`), and the reference's `/home` was never captured by the census, so no `/home`-specific row is claimed | 0 |
| FU-26 | CEILING | Recorded, not scored. CC-30 — `/home` default view | resolves to `/objects/probes?viewId=a95ab180-…` | resolves to `/objects/people` | **Measured reason:** the default view is workspace data and the parity fixture's default differs from the reference workspace's, so a DOM-level "fix" here would be a fixture change dressed as parity. Belongs to the fixture owner, not this tier | 0 |
| FU-3b | OPEN | CC-6's element-type half — the affordance's element and role contract (the behaviour half is FU-3's ceiling) | `div.sr6iurn` / `div.s1q977n` chain, no `button` and no `role`; "Add column" is `div[role=button][aria-haspopup=dialog]` | `button.record-table-add-new`; "Add column" is `span[role=img][aria-label="Add column"]` | `rust/crates/front-app/src/record_index.rs:1855`; captures `rust/parity/frontui/cc4-9/paird-{port,reference}.json` (both sides, 4 "Add New" nodes at y 154/162) | 0 |
| FU-20b | OPEN | CC-1's named half — a **non-blank** creator name cannot be observed in the parity workspace | the reference's renderer puts the initial in front of the raw name (measured live: `'BBob Diaz'`, `'IInitech'`, `'AAcme Corp'`), but no non-blank `createdByName` row exists in the parity fixture | the port would render the same rule — **derived, not measured**: the parity workspace has no non-blank creator and the 4 other workspaces return 0 member rows | `record_index.rs:7063` (whitespace-only raw), `created-by/capture-createdby-cell.mjs` + `created-by/run-cell-probe.sh`; closes with a **port-side** seeded non-blank creator row, never by writing the reference | 0 |
| FU-27 | OPEN | The record-row body half of CC-13: the reference makes each value inside a row tabbable, the port makes the row itself tabbable | `table-body` reachable **12** at one rendered row — `div.s1f5mhhy[role=button][tabindex=0]` (row grip), `span[role=checkbox][tabindex=0]`, `a._chip_i928o_1` (the name, focusable because it is an anchor), plus one `div[role=button][tabindex=0]` per multi-value cell; `reachableTabindexTally` `div[tabindex=0][role=button]` 26 | `table-body` reachable **4** at one rendered row — `div.record-table-row.record-row-link[tabindex=0]`, `div.record-row-grip[role=button][tabindex=0]`, `button.record-table-add-new`, and an `input[type=checkbox]` with no tabindex; `div[tabindex=0][role=button]` 9, `span[tabindex=0]` **0** | `record_index.rs:1602` (header grip) and the row/cell composition in the same file (class sites `:1850`/`:2399`/`:2565`/`:2651`); the name-cell half is **FU-16**, which is the same root cause seen from the anchor side — closing FU-16 (name as an anchor) closes two of these four tab stops, the rest is per-value cell buttons | 0 |
| FU-28 | CLOSED | Refutation: the classifier, not the product. The "navigation chrome lost 11 tab stops" reading of CC-13 does not survive the equal-shape pair | reachable `nav-rail 2` + `document-other 11` = **13** — the reference's drawer items carry hashed classes (`a.navigation-drawer-item ssah544`), so the region rule puts most of its own chrome in `document-other` | reachable `nav-rail 13` == **13** once the two buckets are folded; the port's chrome is named (`drawer-header-button`, `drawer-tab`, `a.drawer-item`, `t-popover-trigger`) | instrument `rust/parity/frontui/drag-handle/probe-drag-and-focus.mjs` `REGION_RULES` (the `nav, aside, [class*="sidebar"] … [class*="drawer-item"]` arm) and `nav-rail` sample lines in `dragfocus9-{port,reference}` logs. Recorded so a later batch cannot file `2 vs 13` as a divergence: the two sides are equal and the labels are not | 0 |

| FU-29 | CLOSED | The port's merge gate reported an unanswered target as a refusal. `record_allows_merge_permissions` tested `can_update` and `can_delete` against `Some(true)`, which folds `None` (the server never answered for this target) and `Some(false)` (the server refused) into one answer, so while `/metadata` `recordPermissions` returned one empty list for every target the UI told every reader that their records lacked permission | no reference leg exists for this state, and the row says so rather than pretending one: the reference answers one explicit boolean per target (100 rows for 100 targets, leg `at-limit-100`), so it never holds an unknown to word | pre-fix: the alert "Every selected record must allow both update and permanent delete to merge" on any 2-plus selection whose object grant allows merge. Post-fix: an unanswered selection renders "Record permissions could not be loaded for the selected records", and the action still refuses | `rust/crates/front-app/src/record_merge.rs:208` (the branch), `:282` and `:290` (`unwrap_or_default()` makes an absent target a `None`), `record_index.rs:3530` and `:4924` (memo plus alert); pins `an_unanswered_target_gates_as_unavailable_not_denied`, `an_explicit_refusal_still_gates_as_denied`, `a_fully_answered_grant_opens_the_gate`; flip log `rust/parity/frontui/merge-gate/flip.log` — `BASE_RC=0`, both legs `rc=101` reddening exactly that one pin, both restores `rc=0`, tree byte-identical to the snapshot | 0 — the server half (`PR-2`, `PR-4`, `PR-8`, `PR-10`, `PR-12`, `PR-14`, `PR-24`, `PR-26`) stays OPEN with the census lane; this row closes only the wording defect |

### How these rows count

The state cell holds exactly one state word so a tally can read it; where a row has two halves the other
half is its own `FU-nb` row rather than a second word in the cell. Counting rule, as implemented in
`rust/parity/frontui/block-state-tally.py`: a row is state-countable only when it matches
`^\| <ID> \| <STATE> \|`, i.e. the state sits in the second cell of an id-bearing row. That script reports
`STATE_ROWS` (decisive) separately from `PROSE_TOKENS` (not decisive) because the words OPEN/CLOSED/CEILING
also occur in the prose that explains a row, and a bare word count overstates coverage.

Against the coordinator's instrument, measured on the tip it runs: `rust/tools/ledger-open-rows.py` matches
ids with `^((?:CC|CO|DT|KS|MO|PR|FO|UI|WF)-[0-9]+[a-z]?)\b`, which has no `FU` alternative, so **none of these
31 rows (15 OPEN / 14 CLOSED / 2 CEILING) reach the published tally** — the 227 scored / 121 open reading is
not coverage for this tier. Two ways to fix it, both the coordinator's call: widen that alternation to include
`FU`, or have this lane re-key its rows into an already-counted family. The lane does not re-key unilaterally
because the `FU-n` ids are cited by name in `ui-parity-diff.md` and in three lane docs. The measurement of both
defects, and the paste-ready counted text for the census lane's `CC-13` row, are in
`rust/parity/frontui/census-row-handoff-2026-12-06.md`.

### Headings in this file that are narrative, not rows

So the tally can exclude them rather than read them as clean:

| heading | line | character |
| --- | --- | --- |
| *How to splice this file into `rust/UI_PARITY.md`* | `:2` | narrative — splice instructions (operations 1–4), no finding |
| *The created-by cell …* | `:37` | finding, now carried as **FU-20** |
| *The caret colour …* | `:142` | finding, now **FU-4** |
| *The motion tier — `GENERATED motion-parity-diff`* | `:158` | mixed: the tier's instrument state is narrative; its per-token findings are the `motion-parity-diff` block's own rows (UI-1 says that block carries 0 state markers across 7 table rows) |
| *The objects family* | `:205` | finding, now **FU-24** |
| *The Tier 3 / Tier 4 census divergences* | `:214` | mixed: the table inside it is narrative about nine census rows; its live items are **FU-3**, **FU-6**, **FU-23**, **FU-25** |
| *The command menu's ARIA* | `:232` | finding, now **FU-21** |
| *The file-upload and record-permissions plane* | `:270` | finding, now **FU-22** |
| *The name cell opens the full record page* | `:287` | finding, now **FU-23** |
| *The flip proof for the census rows* | `:337` | narrative — the flip ledger for FU-21/FU-22/FU-23, no independent row |
| *The CC-11 / CC-12 / CC-13 row operations* | `:358` | finding, now **FU-7**, **FU-8**, **FU-9**, **FU-12**, **FU-13** |
| *The CC-4 … CC-9 row operations* | `:390` | finding, now **FU-1**…**FU-6** and the FU-14…FU-17 splits |
| *FU- rows — this tier in census row grammar* | `:428` | the 31 state rows themselves |
| *How these rows count* | `:511` | narrative — the counting rule, no finding |
| *Headings in this file that are narrative, not rows* | `:527` | narrative — this table |
| *For the coordinator* | `:556` | narrative — coordination text plus three measured corrections to the request; no finding, and no row of the UI ledger depends on it |
| *The merge gate against a dead `recordPermissions` resolver* | `:644` | mixed: the server-side emission spec and the flip log are narrative; the finding is **FU-29** |

The line numbers in the middle column were read off `grep -n '^#' rust/parity/frontui/2026-12-05-ledger-rows.md`
after this section landed (the file was 417 lines before it). They name headings, not content that can move
under a later append, and any re-count can re-derive them with that same command — the state counts, which
are what the tally consumes, come from the instrument above rather than from a line number.

### For the coordinator (this lane does not own `rust/UI_PARITY.md`)

The requested `what_closes_it` line for the CC-15 row — *"Frontend owner (front-ui lane): the UI ledger now
carries this as FU-15 with a measured state…"* — was checked against the file before writing, and three of
its coordinates do not hold. Recorded so the correction is mine to state rather than a silent edit:

1. **CC-15 is not at `rust/UI_PARITY.md:294`.** On `origin/main` (`316c2363`) the row is at `:8782`, and it
   is still at `:8782` at `28edd11f` (that commit adds 26 lines to the `coordinator-rows` block far below).
   Line 294 of main is inside a reference cache-cadence narrative bullet.
2. **The id is FU-18 / FU-19, not FU-15.** In this section FU-15 is the record-surface semantics row (the
   old CC-27). Say the word and the numbers can be reassigned, but two lanes cannot both mean "FU-15".
3. **The line may already be unnecessary.** The UI-1 filing is at `28edd11f`, which is on your local `main`
   and is **not** an ancestor of `origin/main`, and at that rev CC-14/CC-15 already read
   `CLOSED — premise correction` with a "Do NOT add a Workflows/AiTemplates `SettingsSection` variant"
   instruction — the same conclusion FU-18/FU-19 reach from the same tracked captures, re-measured here by
   `python3 rust/parity/frontui/settings-sections/score-slugs.py .`. So the census lane's ordering to add
   those sections is already reversed there; when `28edd11f` lands on `origin/main` the FU- ids can simply be
   appended to those two rows' last cell as a pointer, which is a one-cell edit in the census lane's own
   source file (`.worktrees/coverage-census/rust/parity/coverage-census-2026-12-05/ledger-rows.md`, spliced
   by `rust/tools/batch/fold.sh`) — not something this lane may write.

Text to carry over, if you still want the pointer, with the corrected ids:

> Frontend owner (front-ui lane): the UI ledger now carries this row as **FU-18** (and CC-15 as **FU-19**),
> state CLOSED — premise correction, measured two-sided in `rust/parity/frontui/settings-sections/`. Check
> the FU- row for the current status; do not add a Workflows/AiTemplates `SettingsSection`.

One consequence for your UI-1 tally, from the instrument above: `ui-parity-diff` holds 186 table rows and
`front-ui-rows` 42, and **neither has a single id-bearing state cell** — the block counts are 0, not small.
After this section splices, `front-ui-rows` carries 28 state rows. The `ui-parity-diff` block stays at 0
until its narrative is converted too; that block is the coordinator's splice target but its content is this
lane's instrument output, so the conversion of *those* headings is a separate ask — say which and this lane
will do it in its own source file.

#### The 2026-12-06 CC-11 / CC-13 re-measure round (what the instrument now reads, and what voided legs)

Instrument changes, all inside this lane's own `drag-handle/` directory:
`probe-drag-and-focus.mjs` now reports, per matched node, the `draggable` **content attribute** separately
from the **IDL property** (`hasDraggableAttr` / `draggableAttr` / `draggableProp`), classifies every tabbable
into a named region (`REGION_RULES`) with a reachability test (`closest('[hidden],[inert]')` +
`checkVisibility`), and emits `shape` (`headerCells` / `rows` / `nameAnchors` / `rowGrips` / `cells`) plus
seven named sample nodes per region. `score-drag-props.py` turns a pair into `DRAGPROPS|`, `FOCUS|`,
`REGIONDIFF|`, `NORM|`, `NODE|` lines; `check-shape-syntax.mjs` is the offline parse guard for the injected
expression; `run-cc11-cc13-pair.sh` boots this lane's server on :3093 from `/tmp/nudge-target-front-ui` and
runs both legs; `seed-port-rows.sh` seeds rows into **only** the unpinned workspace schema.

The pair every row above cites is **equal-shape**: `dragfocus9-port.json` (01:56:33Z) against
`dragfocus8-reference.json` (01:55:11Z), `anyHeaderCell 12 == 12` and **one rendered record row on each side**.
The reference's row count is not countable through `shape.rows` (its row element has a hashed class), so it was
settled with three independent anchors in a scratch probe: `a[class*="_chip"]` = 1, `[data-testid^="row"]` = 1,
`span[tabindex="0"][role="checkbox"]` = 2 (select-all + the row). Before that, the port was measured at 4 seeded
rows against a 1-row reference (`dragfocus7` vs `dragfocus6`), which is why `table-body` read `13 vs 12` there
and `4 vs 12` here — the earlier pair is kept only as the record of that mistake.

Two environment events in this window, recorded because each produced a leg that reads like a red:

1. **`01:42:46Z` — `nudge_ui_parity` was recreated while a leg was capturing.** The lane server's own log
   (`/tmp/fui-keep3093.log`) shows `event outbox relay tick failed error=error returned from database:
   database "nudge_ui_parity" does not exist` plus repeated `terminating connection due to administrator
   command`. `dragfocus5-port.json` (01:43:18Z, `ready=false`, `regions 6+7`) is **void** and no ledger row
   cites it.
2. **The parity signing key changed under the creds file this lane was told to use.** The re-seeded database
   carries `signingKey.privateKey` fingerprint `c4bba86f`; `/tmp/nudge-server-ui-parity.env` carries
   `82e2b213`, while `/tmp/acs-lane.env` and `/tmp/nudge-server.env` both carry `c4bba86f`. A server booted
   from the first file authenticates nothing — it renders its own error page ("Unable to load settings access:
   graphql returned 1 error(s): Token invalid", `dragfocus5-port.png`) — and the DOM legs look like a broken
   settings page. `run-cc11-cc13-pair.sh` re-resolves the secret through `pg-shared.sh`'s
   `nudge_app_secret_env`, and this lane now boots with `NUDGE_MEASURE_ENV=/tmp/acs-lane.env`.

One fixture fact worth carrying to every lane that renders the record grid: after a re-seed, signing in with the
account in `/tmp/nudge-parity-creds.json` **founds a new workspace** (`b1fa472b-8c1b-41d1-88fd-aa85a49b884d`,
created 01:49:44Z, schema `workspace_ajbkmkagmxj052jomi94lyp1p`, zero rows) instead of joining the instrument's
pinned workspace (`9840ea7c-a2ff-4810-8a4f-e1c1ee1119d7`, created 01:42:47Z, schema
`workspace_90huxmbondqjbmook04069xw7`, one seeded person owned by user `324cd856-a4e3-4661-9d8e-ee9374322336`).
So a port record-index leg lands in an empty grid: headers and column titles render (metadata is provisioned by
the create) and `[class*="table-cell"]` body counts read 0. That is a fixture identity gap, not a renderer
defect, and `seed-port-rows.sh` is this lane's workaround — it writes only into the unpinned schema, so the next
`measure-batch-ledger.sh` still sees the fixture it seeded.

State count from the tracked instrument
(`LEDGER_PATH=rust/parity/frontui/2026-12-05-ledger-rows.md python3 rust/parity/frontui/block-state-tally.py
origin/main WORKTREE`): `origin/main` **28 state rows [CEILING 2, CLOSED 12, OPEN 14]**, this worktree
**31 [CEILING 2, CLOSED 14, OPEN 15]** — +1 OPEN (`FU-27`, the body half), +1 CLOSED (`FU-28`, the chrome
refutation) and +1 CLOSED (`FU-29`, the merge-gate wording), and every one of the 31 now carries a bare state
token: `check-ledger-grammar.py` reads `bad_state=0 bad_cells=0 dups=0` on this file, where it read
`bad_state=20 bad_cells=3` before the rewrite. `FU-7`, `FU-9`, `FU-10`, `FU-11`, `FU-12` keep their state words
and were rewritten onto the equal-shape numbers; nothing was closed by arithmetic.

## The merge gate against a dead `recordPermissions` resolver (front-ui lane, 2026-12-06)

The coordinator's report says the port's `/metadata` `recordPermissions` answers one empty list for every
target. That lands in this lane as a wrong word to the reader, so this section records exactly what my
consumer reads today and exactly what the server has to emit, for meta-converge to build against.

### What my consumer reads today

`RECORD_PERMISSIONS_QUERY` (`record_merge.rs:30`) asks the metadata plane for
`recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } }`,
with each target built as `{"objectMetadataId": <object id>, "recordId": <record id>}` at `:243-251`. The
response is consumed at `:260-279`: the array is walked, an entry is kept only when its
`objectMetadataId` equals the requested object's (`:265`) and it carries a `recordId` string (`:268`), and
the map is keyed on that `recordId` with `canUpdate`/`canDelete` read as `as_bool()`. So order does not
matter to me (it is a lookup, not a zip) and the selection set I send is already the reference's four keys.

Three consequences of one empty list, all in my files:

1. `:260` treats `[]` as success. `.as_array()` on an empty array is `Some([])`, so the
   `"returned no permissions"` error never fires and `fetch_record_permissions` returns an empty map.
2. `apply_record_permissions` (`:290`) does `unwrap_or_default()` for a target missing from that map, and
   `RecordAccessPermissions` is `Option<bool>` + `Default` (`front-core/src/access_context.rs:57-61`), so
   every selected record gets `{"canUpdate": null, "canDelete": null}` written into it.
3. The gate then reads `null` as `no`. `record_allows_merge_permissions` (`record_merge.rs:208-210`, before
   this round) was `can_update == Some(true) && can_delete == Some(true)`, and
   `PermissionContext::allows_merge_records` (`access_context.rs:138-149`) applies the same test per record.
   `None` and `Some(false)` are the same answer there, so an unanswered target and a refused one render
   identically: `selection_access_denied` true (`record_index.rs:3530`), the alert
   "Every selected record must allow both update and permanent delete to merge" (`:4924`), and the same
   sentence out of `PreviewFailed` / `MergeFailed` (`:748`, `:825`).

This is pinned by my own `missing_record_permission_results_fail_closed` (`:1652`), which asserts the
refusal for a missing entry **even when the object-level grant says
`canUpdateAllRecords: true, canDestroyAllRecords: true`**. That part is right and stays: merge is destructive
and unknown must not enable it. What was wrong is that the refusal was reported as a denial.

### What the server must emit

The same contract, written to be forwarded to the lane fixing the resolver — with the request my consumer
sends verbatim, the seven parse rules each naming its own line, the shape→message table, and a curl that
passes or fails without this lane's bundle: `rust/parity/frontui/merge-gate/consumer-contract-2026-12-06.md`.

Answered per point, with the reference's own measured frames as the target (`PR-*` legs, captures in
`rust/parity/metadata-op-extra-2026-12-04/`, all read by the census lane):

1. **One entry per requested target, never a single empty list for a non-empty request.** Reference:
   `at-limit-100` → 100 rows; `interleaved-objects` → 3 rows; `rp-real-pair-sub` → 1 row. Port today: 0 rows
   on every leg. This is the whole fix — everything below is what makes it usable rather than accidental.
2. **`objectMetadataId` and `recordId` echoed byte-for-byte as sent.** My consumer drops an entry whose
   `objectMetadataId` differs (`:265`) or whose `recordId` is not a string (`:268`), so a normalised,
   case-folded, or re-hyphenated UUID reads exactly like a target that was never answered.
3. **`canUpdate` and `canDelete` as JSON booleans, never `null`.** The reference's per-entry payload keys are
   exactly `canDelete, canRead, canSoftDelete, canUpdate` with values present. A `null` in my map is
   indistinguishable from a missing entry, which is the state I now have to call "unavailable".
4. **A visible refusal is `false`, not an absent row.** For a record the caller can address but not destroy,
   answer with the entry and `canDelete: false`. Reserve the missing entry for "this target was not
   evaluated at all" — that is the only way my tri-state gate can tell the two apart.
5. **Over-cap: refuse with an error frame, do not truncate.** Reference `over-limit-101` answers
   `400` with `extensions.code = BAD_USER_INPUT`, one error. If the port instead returns the first 100 rows,
   my map silently lacks the tail and the UI says "could not be loaded" for a request the server chose to
   trim. An error is correct here: `BrowserGraphQLClient::execute_data` turns it into `Err`, which
   `refresh_selection_permissions` surfaces through `selection_permissions_error` (`record_index.rs:4923`) —
   a different, honest message.
6. **Non-UUID target: same treatment.** Reference `non-uuid-string` answers `400` /
   `GRAPHQL_VALIDATION_FAILED`, one error; the port today answers `200` with 0 rows.
7. **`empty-entry` and `empty` list legs already match** (`PR-6`, `PR-28` are CLOSED on the metadata plane) —
   keep those frames, they are the reason the empty-request case is not the bug.
8. **Tell me the field name for permanent delete.** I read `canDelete`. `canSoftDelete` must not be coerced
   into it: my pin `merge_gate_follows_destroy_permission_and_never_soft_delete` (`:1596`) asserts a record
   that can only be soft-deleted cannot be merged, so if the resolver ends up answering `canSoftDelete` into
   `canDelete`, that pin has to be the thing that goes red rather than the feature going quiet.
9. **No client-side cap is being added.** `ordered_record_ids` (`:120`) dedupes and requires ids but does not
   limit length, so if the cap is a server rule I want the server's refusal, not a port-side truncation that
   diverges from the reference's.

### What I changed on my side

`MergePermissionDecision` (`Allowed` / `Denied` / `Unknown`) and `MergeGate`
(`Allowed` / `Denied` / `Unavailable`) in `record_merge.rs:212-280`, with
`record_allows_merge_permissions` delegating to the decision so the action still refuses on unknown.
`selection_merge_gate` classifies a selection; `merge_gate_message` words it. The list page now renders two
different alerts (`record_index.rs:3529-3545`, `:4928-4929`), and `PreviewFailed` / `MergeFailed` / the
conflict-priority alert all take the gate's message instead of a literal. The old memo's silence conditions
are preserved exactly: no alert while the fetch is in flight, for a single selected record, or when the
object grant itself disallows merge.

Three pins, one per branch: `an_unanswered_target_gates_as_unavailable_not_denied`,
`an_explicit_refusal_still_gates_as_denied`, `a_fully_answered_grant_opens_the_gate`. Flip suite
`rust/parity/frontui/merge-gate/flip-merge-gate.sh`, log `rust/parity/frontui/merge-gate/flip.log`.

Once the resolver emits per-target entries, the empty-map path stops being reachable from a healthy
response, and `PR-2`/`PR-4`/`PR-8`/`PR-10`/`PR-12`/`PR-14`/`PR-24`/`PR-26` close on the census lane's
re-measure — not here. `FU-29` is this lane's half and is scored separately.

## Keyboard-shortcut tier: behavioural chords (2026-12-06, `FU-70`+)

`FU-40`..`FU-62` scored this tier from declarations: the reference's bundle registry, the reference
dialog's rendered glyphs, and the port's `HotkeySpec::parse` / raw `keydown` / `aria-keyshortcuts` sites.
Those rows say a listener exists. They cannot say whether the chord fires on the surface its own help row
names, which is the question the tier rests on, and they were measured against a registry artifact
committed ~16 h before the last commit touching the port's front-end sources (the instrument's own
`stale_artifact=1`, filed as `KS-38 CEILING`).

`rust/parity/hotkeys/` adds the behavioural half: a CDP `keyDown`/`keyUp` pair per chord, a
capture-phase observer that records whether the page saw the chord and whether the app consumed it, and a
counted DOM-delta family on both sides in the same run. Provenance, the fixture census and the two
discarded capture attempts are in `rust/parity/hotkeys/MANIFEST.md`; the verdict glossary is in
`rust/parity/hotkeys/README.md`.

Counted reading of the published block on this tip, from
`python3 rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py --check` (stored before and
after in `rust/parity/hotkeys/static-rescore-2026-12-06.txt`):

```
KS_TALLY rows=39 combos=30 CLOSED=26 OPEN=9 OPEN-PORT=1 OPEN-SCOPE=1 CEILING=2 raw_listener_files=3 aria_tokens=11
KS_XCHECK dialog_groups=3 dialog_tokens=10 modal_groups=3 modal_rows=8 dialog_only=1 aria_unbound=2 stale_artifact=1 legs_broken=0
KS_MOVEMENT closed_to_open=0 open_to_closed=18 untracked_new=1 tracked_absent=1
```

`open_to_closed=18` is not a fix - it is `674a87e6` registering chords the old baseline could not count.

## The behavioural pair (people-table, port `13:50:02Z` / reference `13:52:16Z`)

Stamped in `rust/parity/hotkeys/people-table/2026-12-06/score.txt`: `PAIR_MISMATCH=0 skew_s=134
settle=1100/1100 cleanStart=True/True`, `PROBE side=port legs=60 keydown_seen=60 dirty_start=0
PROBE_BLIND=0` against `PROBE side=ref legs=59 keydown_seen=59 dirty_start=0 PROBE_BLIND=0`,
`WRITES port=0 ref=0`, `TOKEN_PROBE http=200 fields=162 errors=False`, `FIXTURE rows_port=2
rows_ref=1`, and
`TALLY MATCH=8 MATCH-PARTIAL=7 PORT-ONLY=2 QUIET-CONSUME-PORT=1 REF-QUIET-CONSUME=7 SILENT-BOTH=20 SKIPPED-READ-ONLY=1 SWALLOWED-BOTH=7 UNBOUND-PORT=7`.
Each chord was pressed three ways - document focus (`raw`), after one ArrowDown (`primed`), and after a
row click (`gridfocus`) - so a chord that only works from one precondition is visible as a divergence
instead of hiding behind a MATCH.

The raw `port.json` of this pair is not in the directory: the `14:01Z` attempt, made after the Fix-A
edit, died when the batch recreated `nudge_ui_parity` under it and its failure stub overwrote the file
(`CAPTURE_FAILED NO_ROWS on nudge /objects/people bodyLen=335`, and on the command-menu screen
`sign_in attempt=1 emailSet=false path=/`). Both stubs are banked outside the repo, listed in
`rust/parity/hotkeys/MANIFEST.md` as a DB casualty. The reference half (`ref.json`, `13:52:16Z`) is the
intact one from this pair, and `score.txt` carries both sides' per-leg delta families, so every verdict
below is traceable to a measured two-sided run - `FU-83` is the re-capture that restores the raw port
artifact.

**Fold warning for this branch, stated plainly.** `fedc6d0d` is the only Rust change in this pass and it has
never been compiled: the lane's target dir was reclaimed and batch BM073's `cargo test --workspace` harness
was live, so a cold `-j 1` build was deferred rather than starve the batch. It sits on the remote because the
instrument commit was made on top of it, and this repo does not rewrite pushed history. A fold of
`feature/front-ui` must therefore wait for `cargo test -p nudge-front-app` on both new pins and for the
post-fix chord pair (`FU-83`): no row above claims the fix works, and `FU-70` stays OPEN until a re-measure
says otherwise.

| ID | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FU-70 | CLOSED | **Ctrl/Cmd+A needs a row subject.** `KS-9`, `KS-20` (bound in code) become behavioural: the binding exists but answers from the wrong precondition. | `ctrl+a` and `meta+a` each move the selection family from all three preconditions - checked 0 to 1, page-total 0 to 2, selected-label 0 to 1, body 291 to 305 chars - including with document focus, where no row is current. | after the arm was hoisted above the subject gate, all six legs (`raw`, `primed`, `gridfocus`) are MATCH on both sides: `consumed=True` with the same `d=selection,text` delta families from document focus and from a row click, where the pre-fix pair scored UNBOUND-PORT. | `record_index.rs:3737` (parse), `:3793` (the subject gate), `:3813` (the select-all call that sat below it); shipped on this branch as `fedc6d0d`, built green by the KO-81 leg (binary 14:42Z); legs `rust/parity/hotkeys/people-table/2026-12-06/score.txt:33-35,49-51` | 3 runs x 2 sides, `people-table/2026-12-06{,-confirm}/` + `consistency.txt` |
| FU-71 | OPEN | **Enter on a clicked row does nothing on the port.** | `Enter/gridfocus` opened the record: url gained `?panel=%2Fobject%2Fperson%2Fbc41a498-…`, the panel went from empty to "Bob Diaz", inputs 3 to 4. | `Enter/gridfocus` is UNBOUND-PORT - the chord reached the page, was not consumed, no field moved. The port's activation is an element keydown on the row node, and the grid handler's Enter arm reads `focused_row`, which a mouse click never sets. | `record_index.rs:3763` (`current = focused_row.or(target_index)`), `:3793` (subject gate), row markup `:2527-2537`, element keydown activation `:2574-2587`, `row_activation_chord()` `:190-191` | 0 |
| FU-72 | OPEN | **Cmd+Enter opens a record on the reference and is only a create-form submit on the port.** | `meta+Enter/raw` consumed the key and opened the same `?panel=` record url (focusedRow 0 to -1). Caveat recorded, not hidden: that leg's before snapshot already carried a keyboard focus left by the previous leg, so the two sides are not state-matched - the ArrowDown-primed leg is the one that makes this a contract, and it is in `FU-83`. | `meta+Enter/raw` inert (UNBOUND-PORT). The port parses `ctrl+Enter, meta+Enter` only as the inline-create submit, which requires the create row to be open, and `ctrl+Enter` scores SILENT-BOTH. | `record_index.rs:3744` (create_submit), `:5381` (its only answering site) | 0 |
| FU-73 | OPEN | **Ctrl+J is unbound on the port and its reference effect is still unnamed.** `KS-11` from declaration to behaviour. | `ctrl+j/raw` was consumed (bubbled=False) and body text grew 291 to 427 chars with no url, dialog, panel, input or focus change - so a region rendered, and the snapshot fields do not say which. | no binding at all: the 31 `HotkeySpec::parse` sites in `front-app/src` carry no `ctrl+j`, and the leg produced no delta. | no port site (nearest registry `hotkeys.rs:164`, help note `hotkeys.rs:258-262`) | 0 |
| FU-74 | OPEN | **`x` keys off a different focus precondition on each side.** | `x/raw` and `x/primed` both select (checked 0 to 1, page-total 0 to 2). `x/gridfocus` does nothing - the reference treats a mouse-clicked row as no selection subject. | `x/raw` MATCH. `x/primed` is QUIET-CONSUME-PORT: the chord reached the page, `preventDefault` ran, and no counted field moved. `x/gridfocus` is the mirror - PORT-ONLY, the port selects where the reference is inert. | `record_index.rs:3735` (grid_select), the click path `:2569-2573` (drag-suppress only, no focus set), gate `:3793` | 0 |
| FU-75 | OPEN | **Space activates a row on the port and does nothing on the reference.** | inert in all three legs - consumed=False, bubbled=True, no delta on any leg. | `space/primed` is PORT-ONLY and moves eight families at once (focus-owner, row-focus, overlay, panel, route, modal-content, text) - the port routes Space through row activation. `space/raw` and `space/gridfocus` are SILENT-BOTH. | `record_index.rs:190-191` (`row_activation_chord()` = "Enter, space"), element leg `:2579` | 0 |
| FU-76 | OPEN | **The search overlay opens without giving focus to its input.** `KS-2`, `KS-12`, `KS-23`. | `/`, `ctrl+k`, `meta+k` each move the focus owner into the palette input (activeTag BODY to INPUT, focusedIsInput true, activeCls `_input_9s89k_1 _sm_9s89k_64`) as well as rendering the panel - so the first keystroke after the chord types into the search. | the same three chords are MATCH-PARTIAL: panel, fields and text all move (body 291 to 442 on the `/` leg) and focus-owner does not, in any of the three legs. Not yet a code verdict: a one-off probe on a fresh page and across repeated Escape-then-`/` cycles shows the port's input taking focus (`PANEL_INPUT_FOCUS=FOCUS_OK`, `INERT=false`), so the battery's missing family is sequence-dependent - re-measure the isolated chords before changing the focus call. | `command_menu.rs:1027-1040` (`request_animation_frame` focus), `:1199-1212` (the `Show when=mounted` panel and its input) | 0 |
| FU-77 | OPEN | **`@` lands on a different surface.** `KS-3`. | renders an in-page Ask AI panel - panelText "Ask AI / What can I help you with? Summarize thi…", one more input, body 291 to 430, url unchanged. | scored MATCH-PARTIAL but the change is a navigation: route moves (to `/chat`) along with table-shape and overlay, so the user leaves the table to ask. | `command_menu.rs:222` (`ASK_AI_ROUTE = "/chat"`), `:686` (`ask_ai` spec) | 0 |
| FU-78 | OPEN-DOC | **The port's help dialog lists one General row where the reference lists two.** | dialog renders 4 groups / 11 rows, General 2: "Open search" with `⌘K` and "Mark as favourite" with `⇧F`. | renders 4 groups / 10 rows, General 1. The port's own source note (`hotkeys.rs:258-262`) already records that the reference registers `/`, `@`, `Ctrl+j`, `Ctrl+o`, `Delete` and `Shift+F` without listing them, so the missing entry is documentation; the chord's behaviour is the ceiling in `FU-81`. | `hotkeys.rs:263` (`SHORTCUT_GROUPS`), note `:258-262` | 0 |
| FU-79 | OPEN | **The port spaces a chord's glyphs the reference does not.** Found through an artifact defect: the dialog label rule stripped the chord by a suffix match, so the port's spaced text failed the strip and the row appeared to name its own shortcut. | the help row's rendered text ends `⌘K` as one run - the strip rule matched and the label came back "Open search" (4 groups, 11 rows). | the same row's text is `Open search ⌘ K`: `.t-shortcuts-chord` is `display:flex` with a gap, so each `kbd` is its own flex item and the text layer inserts a separator. The chip's own `aria-label` carries the chord once, so nothing is announced twice - the measurable difference is the rendered spacing, and the doubled label was the instrument's. | `primitives.css:626-632`, `:634-638` (the two gaps), renderer `hotkeys.rs:287-335`, corrected strip `capture-chords.mjs:156-176` | 0 |
| FU-80 | CEILING | **The navigation chords cannot be scored on the shared fixture.** | 7 legs (ArrowDown, ArrowUp, `k`, shift+Enter across the raw and primed states) are REF-QUIET-CONSUME: consumed, no counted field moved. The reason is measured, not assumed - `j/raw` moves focusedRow -1 to 0 and every further move is inert, because the parity workspace this session is credentialed for has 1 person row (`FIXTURE rows_ref=1`). | the port has 2 rows in the same fixture and its legs do move row-focus, so the pairing is not comparable on these chords. The reference's 8-person workspace is not usable here: signing into it can provision membership on a read-only host. | `rust/parity/hotkeys/people-table/2026-12-06/ref.json` legs `ArrowUp`, `k`, `shift+Enter`; fixture census in `MANIFEST.md` | 0 |
| FU-81 | CEILING | **⇧F cannot be observed on the reference.** | the leg is synthesised `SKIPPED-READ-ONLY` - favourite is a record write and the reference is read-only, so no chord-behaviour claim is made for it from either side. | the port's leg is measured: the chord reached the page, was not consumed, nothing moved - consistent with no binding. | no port site (help note `hotkeys.rs:258-262` names ⇧F as reference-only) | 0 |
| FU-82 | CEILING | **The side-panel chords are outside the instrument's counted fields.** | `ctrl+o` and `meta+o` score SILENT-BOTH: the reference consumes neither and `asides` stays 1, so the instrument cannot distinguish "the panel closed" from "nothing is bound". | the port binds both, and the legs move nothing countable either. Closing this needs a field that records the panel's open state, not a new chord run. | `side_panel.rs:567` (parse), `capture-chords.mjs` snapshot field list | 0 |
| FU-83 | OPEN | **The tier still rests on one screen and one pre-fix dist.** command-menu has no pair at all: the `13:54Z` reference half reached 5 legs, the port half failed sign-in because the batch recreated `nudge_ui_parity` mid-run. people-table's raw port artifact is the matching stub, and every row above was measured against the bundle served before the `FU-70` fix was built. | the reference half of the people-table pair is intact and dated; the command-menu chords (`Escape`, `Backspace`, arrows, `Enter`) have no reference behaviour recorded. | the rows above are the pre-fix port reading; a post-fix run is needed to move `FU-70` to CLOSED, and the `meta+Enter` leg needs the primed state to be state-matched. | `rust/parity/hotkeys/run-chord-pair.sh`, `people-table/2026-12-06/{ref.json,score.txt}` | 0 |


## UI-25: the /welcome body census is two-sided now (2026-12-06)

Instrument `rust/parity/frontui/welcome-body-census.mjs` (per-sample body/head counts, per-tag body histogram,
and a BODY-rooted outline carrying geometry + paint for every node), scored by
`rust/parity/frontui/score-body-census.py`. Four halves captured 14:32:03Z-14:32:22Z in one process against
`:3001` (reference, page-load only) and `:3076` (port) at two viewports, under
`rust/parity/frontui/welcome-body-2026-12-06/`. At 1440x900:

    BODY_TOTAL port=31 ref=36 delta=-5
    CHAIN_TO_FORM port=BODY/DIV/DIV/DIV/DIV/FORM wrappers=4
    CHAIN_TO_FORM ref =BODY/DIV/DIV/DIV/DIV/DIV/DIV/DIV/DIV/FORM wrappers=8
    ANON_DIV port=15 ref=23 delta=-8 ; ANON_DIV_INERT port=13 ref=19 painted port=2 ref=4
    LANDMARKS port=14 ref=12 kinds=12 real_missing=0 bundler_only=1 geometry_diffs=2
    VERDICT landmark-shape-equal anon_div_delta=-8 geometry_diffs=2 count_mismatch=0 body_delta=-5

The census lane's `div -8` is real and it is wholly **anonymous wrapper depth**: the reference nests eight
BODY-to-FORM levels where the port nests four, and 19 of its 23 textless divs paint nothing (13 of the port's
15). The two painted ref-only wrappers and the two painted port-only ones are full-viewport background
containers - the port applies the same background one level up, so the paint lands without the extra nodes.
The rest of the count noise is trunk: `BUNDLER_NODE SCRIPT` (2 port-only loader scripts) and `SPAN +1`.
Every node a user can see or reach exists on both sides (`real_missing=0`), and the only geometry differences
at 1440x900 are the heading width and the avatar-initial glyph, both from the served workspace name - the
scorer keys landmarks on the tokens present on BOTH sides so a fixture identity cannot masquerade as DOM
divergence. Copying the eight empty wrappers would move the count without moving the page, so UI-25 is
answered by attribution, not by a product edit; the markup owner is auth-transport
(`front-app/src/auth.rs:84`), which is why the row change is routed to the coordinator rather than written here.

Reference mount race, measured in the same run: body counts `150:2 400:2 700:2 1200:9 2500:36 4000:36`. The
settled 36 is reached only after the UI tier's fixed 1200 ms post-navigation settle, so a reference half read
at 1200 ms measures a partial page. That is the UI-26 LATE_MOUNT evidence and the reason the wait is stamped
rather than silently lengthened.

At 768x1024 the landmark set still pairs (`real_missing=0`) but 11 geometry diffs appear. A box probe
(`html/body/#root/.auth-layout`: offsetHeight, clientHeight, rect, computed height, box-sizing, zoom) shows
why they are not a renderer verdict: the CDP device override puts `zoom=1.07692` on **both** sides at that
size, the port's `body { min-height: 100vh }` (`front-app/assets/style.css:18`) lays out at 1024 CSS px while
the reference's body carries no min-height and lays out at 950.86 px; under that zoom the port document reaches
1103 px, gets a vertical scrollbar, loses 15 px of width, and every landmark shifts x-7/y+39. At 1440x900
`zoom=1` and the same chain fits exactly. `score-768x1024.txt` therefore records one measurement-condition
artifact plus one real rule difference, filed as FU-84.

| ID | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FU-84 | OPEN | **`body { min-height: 100vh }` overflows the layout viewport under page zoom, so the whole auth page loses a scrollbar's width.** The rule is correct at zoom 1 and wrong at the 1.07692 zoom Chrome applies at 768 CSS px: min-height is resolved against `vh`, not against the zoomed layout box. | body has no `min-height` (`minH=0px`), lays out at 950.86 px, document `768x1024`, `scrollHeight=1024`, no scrollbar. | `minH=1024px`, document rect `753x1103`, `scrollHeight=1103` - a 15 px vertical scrollbar and every landmark moved x-7 / y+39 at the same `zoom=1.07692`. | rust/crates/front-app/assets/style.css:18 | 2 sides x 2 viewports; `welcome-body-2026-12-06/{port,ref}-768x1024.json` |

## UI-26: every wait is now readable from the artifact (2026-12-06, `rust/parity/ui-tier/2026-12-06-c8dbb4b5-ui/`)

`appliedWaits` was added upstream naming two of the three waits; the capture-level settle - the one a
scenario can declare and the runner can ignore - was still unstamped, so this lane added it and re-ran the
tier on the merged tree. Reader: `python3 rust/parity/frontui/stamp-waits.py <run-dir>`. All 10 halves, one
process, `UI_PARTIAL=0`, `SEEDED_UI_MEASURE_DONE=1`, 51 s:

    WAIT welcome-nudge/reference   settleMs=900 postNav=1200 ceiling=30000 pollApplied=False declaredMs=None
    WAIT signin-nudge/reference    settleMs=900 postNav=1200 ceiling=30000 pollApplied=False declaredMs=None
    WAIT password-nudge/reference  settleMs=900 postNav=1200 ceiling=30000 pollApplied=False declaredMs=None
    WAIT toast-nudge/reference     settleMs=900 postNav=1200 ceiling=30000 pollApplied=False declaredMs=250 declaredApplied=False
    WAIT objects-nudge/reference   settleMs=900 postNav=1200 ceiling=30000 pollApplied=True  ready=ready declaredMs=None

So the toast scenario's declared 250 ms is not a measurement condition any more - the artifact says it was
declared and not applied, and says what was applied instead (900, after the 1200 post-navigation settle).
That closes the evidence half of UI-26 as a stamp; no wait was lengthened, so no leg changed meaning.

Correction to the UI-25 paragraph above, from the same instrument: the tier's *effective* reference wait is
the sum - `POST_NAVIGATION_SETTLE_MS + capture.settleMs` = 2100 ms - not the 1200 ms figure my census
samples were taken at. At 2100 ms the reference /welcome reports its settled 36 body nodes on both halves
(`welcome 36/31`, `signin 36/31`, `password 45/38`, `toast 63/57` ref/port, head `1198` vs `41`), which is
why the tier's reference halves were never reading a partial page. The mount window is still real for a
capture that stops at the settle alone: the same page measured at 1200 ms after navigation held 2 nodes in
one pass and 9 in another.

The two runs also expose a phase defect the tier has been carrying silently. `toast` measured **5
differences** at tip `9a831b66` and **0** at tip `c8dbb4b5` - same sources behind the leg, same `dom`
fingerprint `cd8eeab1`, different screenshot. The 5 paths were the countdown/progress width:
`rect.width ref=221.171875 port=222`, `style.width ref=221.172px port=222px`, and the same pair on
`progress.children[0]`. `prepare` pauses every live animation at `currentTime = 1500`
(`rust/tools/ui-parity-scenarios.mjs:177-186`) precisely to make these legs comparable, so a run where the
pin holds reads 0 and a run where a toast animation starts after the pause reads ~1 px of interpolation as a
divergence. Filed as FU-85 because a leg whose verdict depends on which run you kept is not a contract.

| ID | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FU-85 | OPEN | **The toast countdown leg is run-dependent: the animation pin does not cover a toast that starts after it.** Two back-to-back runs of the same tree returned 5 and 0 differences on one `dom` hash. | countdown `rect.width=221.171875` (`style.width 221.172px`) in run 1; `222` in run 2 - the reference's own value moved between runs. | `222` in both runs (integer, no interpolation observed). | rust/tools/ui-parity-scenarios.mjs:177 | 2 runs x 2 sides, `ui-tier/2026-12-06-{9a831b66,c8dbb4b5}-ui/toast-diff.json` |

## Hotkey pair re-captured on the current bundle (2026-12-06, `rust/parity/hotkeys/people-table/2026-12-06/`)

`sh rust/parity/hotkeys/run-chord-pair.sh SCREENS=people-table` against tip `ea2bd769`, bundle
`nudge-front-app-76b78b282e1a9b6f_bg.wasm` built 14:44:34Z from the merged tree - so the dist that produced
these halves contains the `fedc6d0d` answer that had never been compiled. Both halves are live: 62 legs each,
`capturedAt` 14:49:08Z (port) and 14:51:13Z (reference), `rows_port=2 rows_ref=1`, no
`UNAUTHENTICATED` / `div.record-error` frame in either artifact.

    TALLY (this run) MATCH=13 MATCH-PARTIAL=7 PORT-ONLY=1 REF-QUIET-CONSUME=7
                     SILENT-BOTH=22 SKIPPED-READ-ONLY=1 SWALLOWED-BOTH=7 UNBOUND-PORT=4
    TALLY (run6)     MATCH=8  MATCH-PARTIAL=7 PORT-ONLY=1 QUIET-CONSUME-PORT=1 REF-QUIET-CONSUME=7
                     SILENT-BOTH=15 SKIPPED-READ-ONLY=1 SWALLOWED-BOTH=2 UNBOUND-PORT=4

The `FU-70` fix bites, and it bites on the leg the row named: `ctrl+a` and `meta+a` at `raw` moved from
`UNBOUND-PORT` (port `consumed=False`, no delta) to `MATCH` with the same `d=selection,text` on both sides.
`MATCH` went 8 to 13 across 62 legs (run6 carried 60: the `gridfocus` legs for `Enter`, `space`, `shift+x`
are new since, so the totals are not a pure like-for-like improvement).

Unchanged against run6, so the rows stay open with the same direction: `/`, `ctrl+k`, `@` are
`MATCH-PARTIAL` (the palette/panel opens but the port keeps `bubbled=True` and does not move the focus owner
- `FU-76`, `FU-77`); `space/primed` is still the only `PORT-ONLY` (FU-75); `ctrl+j` and `meta+Enter` are
still `UNBOUND-PORT` (FU-72, FU-73); `shift+f` remains `SKIPPED-READ-ONLY` (FU-81) - favourite is a record
write, so no claim is made for it from the reference. The dialog still renders 4 groups with 10 rows against
the reference's 11 (FU-78).

## Chord tier repeatability, 2026-12-06 late (post-KO-81 build)

`FU-70` moved OPEN to CLOSED on three independent two-sided runs of the same binary (built 14:42Z, after
`fedc6d0d`) against the same seeded fixture: `2026-12-06` (tracked pair), `2026-12-06-r2` (scored, hashed,
directory removed), `2026-12-06-confirm` (kept pair). Each run reported 62 legs per side and the same
`TALLY MATCH=13 MATCH-PARTIAL=7 PORT-ONLY=1 REF-QUIET-CONSUME=7 SILENT-BOTH=22 SKIPPED-READ-ONLY=1
SWALLOWED-BOTH=7 UNBOUND-PORT=4`. Every `CHORD|chord|phase` key and every class repeated: zero class
diffs between the tracked pair and the confirm pair. The only variance is two reference-side `deltaKeys`
sets (`Enter/gridfocus`, `meta+Enter/raw`), so `FU-71`, `FU-72`, `FU-73` keep their direction. Stamp:
`rust/parity/hotkeys/people-table/consistency.txt`.

One instrument limit is worth naming before these classes are read as parity: `score-chords.py:141` decides
`MATCH` from the delta families alone once both sides changed, so a leg can be `MATCH` while the two sides
stop the event differently. On all six `ctrl+a` / `meta+a` legs the reference reports `bubbled=False`
(stopPropagation at its own handler) and the port `bubbled=True` (the chord still reaches the document
listener), in all three runs. Both sides select the same rows, so no divergence is filed for it - but any
future port-side document listener would see a chord the reference has already swallowed, and a scorer
change that folds `bubbled` into `MATCH` would turn these six legs into `MATCH-PARTIAL`.
