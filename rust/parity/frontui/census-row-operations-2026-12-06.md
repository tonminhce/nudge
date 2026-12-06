# Census row operations, re-checked by the front-ui lane (2026-12-06)

Extracted out of `ui-parity-diff.md` because `rust/tools/batch/fold.sh` splices that whole file
into the `GENERATED ui-parity-diff` region and `rust/tools/ledger-open-rows.py` matches a row id
as a PREFIX of the first cell - so these narrative tables registered as second copies of the
census lane's `CC-*` ids. The census lane owns those ids; this file is the refutation evidence,
and the countable statements live as `FU-*` rows in `2026-12-05-ledger-rows.md`.

### The coordinator's five CC items, re-checked against this tip (`ae9096b4`) — three are already closed

The CC-4..CC-9 rows were quoted to me as open. Each was re-verified against the source on this branch
before writing anything, because a ledger row naming a line that does not contain the claimed code sends
the next reader after a phantom. Measured with `grep -n` on `ae9096b4`, no build:

| item | quoted anchor | what the tip actually has | verdict |
| --- | --- | --- | --- |
| CC-4 command-menu ARIA | `front-app/src/command_menu.rs:1243` carries `role=listbox`/`role=option` + "Commands and records" | `:1243` is `<div id="command-menu-results">`; `role="listbox"`, `role="option"` and `"Commands and records"` each grep **0** times in `command_menu.rs` | **CLOSED** — the port emits neither, which is the stated reference contract |
| CC-6 create-record button | `record_index.rs:1812`, `:5236`, `record-create-panel[role=dialog]` | `:1812` is `.collect::<Vec<_>>();` and `:5236` is a `record_table_row(...)` call. The real surface is `record_index.rs:1831`/`:1833`/`:1836`/`:1837` (`<button type="button" class="record-table-add-new" on:click=move |_| on_add.run(())>`) | anchor **WRONG**, surface **REAL** — stays a divergence row, but the fix is a product decision (delete a user-facing button), not a parity slip |
| CC-7 caret colour | port computed `rgb(0, 0, 0)` vs reference `color(display-p3 0.2 0.2 0.2)` | `front-app/assets/style.css:58` `input, textarea { caret-color: var(--t-font-color-primary); }` and `front-app/assets/tokens-light.css:164` `--t-font-color-primary: color(display-p3 0.2 0.2 0.2)` — the reference's stated value. Pinned at `front-app/src/main.rs:202` and `:209` | source **MATCHES**; the `rgb(0, 0, 0)` reading is not reproducible from the shipped token, so it needs a fresh two-sided capture before it can be filed |
| CC-8 `/home` empty title | `/home` document title empty | `front-app/src/head.rs:28` seeds `route_title` to `page_title::APP_NAME`, `:40` `document_title()` = `resolve_document_title(route_title, page_titles)`, and `front-core/src/page_title.rs:60-65` falls back to `route_title` when the stack is empty — so an empty title is only reachable if a route writes an empty string | **NOT SUPPORTED** as stated; needs the capture that shows which of the two signals is empty |
| CC-9 `/settings/communications` → Profile | slug/permission resolution `settings.rs:110-115` | `communications` **is** a registered slug: `front-core/src/access_context.rs:214` (`as_str`) and `:248` (`route()`), so `parse_settings_section` (`settings.rs:48-53`) resolves it. `:110-115` is the *permission* fallback: `allowed_settings_sections(...).first()` | mechanism **REASSIGNED** — the fall-through is `section_allowed` (`settings.rs:55-65`) rejecting the account, not an unknown route. The separate real divergence is the slug name: the port says `communications` where the reference says `emails` |
**Every relayed number that did not reproduce.**

| row | what the census said | what one un-cut selector says on this tip |
| --- | --- | --- |
| CC-11 handles | port attaches `cell-drag` to **4** column handles, reference has none | **3** `.cell-drag` on the port, **0** on the reference — but the reference has **3** `.record-table-column-drag-and-drop` and the port has **3** too (`columnDragDropClass 3 == 3`). The handle population is equal; the class *hook* is the delta |
| CC-11 gater | reference has `record-index-container-gater-for-drag-scroll`, port lacks it | the spelling is **`-for-drag-select`** (`gaterDragSelect 0 vs 1`, `gaterDragScroll 0 vs 0`), and the node is inert — computed `userSelect: auto`, `cursor: auto`, `position: static`, `overflow: visible`, `touchAction: auto`, `pointerEvents: auto`, `zIndex: auto`. Every one of those is the initial value of a plain `<div>`, so the wrapper is not observable by this instrument |
| CC-13 magnitudes | port `focusableCount 121 / negativeTabindex 61`, reference `35 / 5` | **71 / 30** on the port and **52 / 3** on the reference (`focusables`, `negativeTabindex`). The direction is right, the magnitudes were not: the relayed pair came from a sampled read — the probe now tallies `tabindex` over *every* `[tabindex]` node, not the 60-node name sample |
| CC-12 pair | port toast `z-index 2147483647` vs reference `10002` | the **toaster already matches** (both compute `10002`); the divergent artifact is the **token** `--t-last-layer-z-index`, port `2147483647` vs reference `2147480000` |
### Row operations

| row | census claim | measured this round | state |
| --- | --- | --- | --- |
| CC-4 | port emits listbox/option roles | roles were already gone; the live delta was three combobox attributes on the input, plus an unexplained `aria 8 vs 10` at the aside level | **CLOSED for menu semantics**: input attributes dropped and the section `role=group` removed, both re-measured rendered (`sem-port.json`: 0 combobox attrs, 0 group nodes, reference 0) and flip-proven (`f5`/`f6`/`f7`/`g5` `rc=101`); the aside-level `aria 8 vs 10` is now accounted (6 default-state `aria-disabled` buttons); toolbar menu roles split out to CC-26 |
| CC-5 | port opens an in-page dialog, reference navigates | the URL protocol is identical on both sides; the port opened from any cell; the reference's surface is not a dialog; the reference's name cell is an anchor | **CLOSED for the trigger → split**: row-centre and third-cell clicks no longer change the URL or mount a dialog (post-fix `els 658→658`, `dialogs 0→0`), flip-proven; panel semantics → CC-27; name anchor → CC-28 |
| CC-6 | reference has no Add-New affordance | both render 4 "Add New" nodes at y 154/162; port is a `<button>`, reference a `div` chain | **CEILING (behaviour) + OPEN (element type)** — clicking the reference's affordance writes a row to a read-only host |
| CC-7 | port caret `rgb(0,0,0)` vs reference `display-p3 0.2` | `caret == color` on every measured field on both sides; port rule was a token where the reference uses the element colour | **CLOSED** |
| CC-8 | port `/home` title empty | port title was `'People'`; reference rule is `{view} - {object}` with a collapse case | **CLOSED** (fixed, flip-proven); heading element delta → CC-29 |
| CC-9 | reference serves `/settings/emails`; port falls through | reference serves `/settings/communications`; port's fall-through was a permission gate the reference does not apply | **CLOSED** |
