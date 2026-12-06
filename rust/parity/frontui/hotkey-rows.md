# The hotkey family — rows for the `front-ui-2` lane (2026-12-06)

Owner: `front-ui-2` (`.worktrees/front-ui-2`, `feature/front-ui-2`). Region: the lane's own rows, ids
`FU-40`..`FU-62`. These are hand-filed rows beside the counted ones the KS instrument emits
(`rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py`, which writes the `KS-*`
`GENERATED` span) — the two families never share an id, so a splice of one cannot move the other.

## What the reference actually exposes, and why the rows split two ways

The reference has **two** hotkey surfaces and they disagree, so neither alone is the contract:

| surface | artifact | counted reading |
|---|---|---|
| the bundle's registration table | `rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json` | 31 raw combos, 29 after normalisation, each with the chunk that registered it |
| the shipped help dialog | `rust/parity/frontui/hotkeys/reference-dialog.json` (+ `.html`, `.png`), captured by `capture-reference-dialog.mjs` | 3 groups, 9 rows, 12 `<kbd>` tokens, 9 unique glyphs |

So the modal is only required to teach what the reference's dialog teaches. A chord the reference
registers but never shows (`ctrl+a`, `ctrl+enter`, `meta+enter`, `shift+x`, `shift+?`) must be
**bound and unlisted** — a port modal that advertises keys the reference's own help omits is a
divergence in the other direction. Where the dialog does show a key (`⌘K`, `esc`, `⌫`, `↑`/`↓`, `↵`,
`→`/`←`), the port's modal lists it.

Dialog-opening legs are measured, not inferred: the same capture run records `triggers`, where
`shift+/` answers `overlayCount 0, dialogRole 0` (nothing opened) and `shift+?` answers the dialog. The
token behind the capture was minted for this lane and probed in the same run —
`tokenProbe` reads `http=200 countable_fields=162 errors=false`, so the artifact is not a
well-formed read over an empty page.

`emit-hotkey-rows.py` scored "bound AND listed in the port modal" for every combo before this batch, so a
binding the reference dialog deliberately hides read as a documentation gap - 18 `OPEN-DOC` rows on this
tree. Its per-combo rule now keys on the dialog glyph set (bound + untaught + unlisted = `CLOSED`, bound +
untaught + listed = `OPEN-SCOPE`, bound + taught + unlisted = `OPEN-DOC`) and falls back to the strict leg
when the dialog leg cannot be read, so a dead artifact cannot silently close rows. Measured on this tree
with the old rule: 39 rows, 8 `CLOSED`, 29 open. With the new rule: 39 rows, 26 `CLOSED`, 11 open.

Two id effects the splice has to carry: the published `KS-25` (`shift+/`, bound at the old
`record_index.rs:3627` with the modal label "Keyboard shortcuts") is no longer emitted — the chord the
reference never registers is gone and the self-referential modal row with it, and the instrument prints
`KS_ROW_NO_LONGER_EMITTED KS-25` for that. A new id (`KS-41`, `space`) appears for FU-46. `--check` does
not write `hotkey-row-ids.json`, so the ids only move when the coordinator runs the instrument for real.

## Rows

| ID | state | divergence | reference | port | file:line | rows |
|---|---|---|---|---|---|---|
| FU-40 | CLOSED | `/` opens the command-menu search — the reference registers it in its shell chunk and its dialog never lists it | registry `/` (`index-D_gRoLXE`); dialog omits it | bound through the parser as the search leg, opens the menu only when no editable element has focus; modal omits it | `rust/crates/front-app/src/command_menu.rs:685` | 1 |
| FU-41 | CLOSED | `@` was unbound: the reference registers it as the ask-AI entry point | registry `@` (`index-D_gRoLXE`); dialog omits it | bound as the ask-AI leg — routes to `ASK_AI_ROUTE` (`/chat`) and closes the menu, same editable guard as `/` | `rust/crates/front-app/src/command_menu.rs:686` | 1 |
| FU-42 | OPEN | `ArrowLeft` / `ArrowRight` move the reference's cell focus inside the table; the port's table has no cell-focus model to move | registry both (`useCombinedFindManyRecords` + `TabListHeight`); dialog teaches both as Move left / Move right | the board arrows exist as raw key handling in `record_views.rs`, and the modal already lists both rows, but no table leg is registered through the parser | `rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json` | 2 |
| FU-43 | CLOSED | `Backspace` was unbound: the reference registers it in its record-index hook and teaches it as "Go back when search is empty" | registry `Backspace` (`useCombinedFindManyRecords`); dialog shows `⌫` | bound as the go-back leg, and only when the query is empty — with text present Escape/Backspace belong to the field | `rust/crates/front-app/src/command_menu.rs:688` | 1 |
| FU-44 | OPEN | `Delete` clears the focused cell's value in the reference; the port deletes through the row menu, not the keyboard | registry `Delete` (`useCombinedFindManyRecords`); dialog omits it | no parser registration: the cell it would act on does not exist, so a binding would have nothing to clear | `rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json` | 1 |
| FU-45 | CLOSED | `Enter` opened a row through a raw key comparison instead of the tier's chord parser, so the registry leg read the row as unbound | registry `Enter` (`DialogInstance`, `TabListHeight`, `useCombinedFindManyRecords`); dialog teaches `↵` as "Open selected list item" | activation is now a declared chord with the Enter and space alternates, Shift+Enter rejected by the spec instead of a separate guard; modal lists the row | `rust/crates/front-app/src/record_index.rs:188` | 1 |
| FU-46 | OPEN-PORT | the port also activates a row on Space, which the reference registry never lists | registry has no space combo (31 unique combos, none is space) | `row_activation_chord` carries the space alternate, so the extra behaviour is now visible to the instrument instead of hidden in a `matches!` | `rust/crates/front-app/src/record_index.rs:188` | 1 |
| FU-47 | OPEN | `Ctrl+J` / `Meta+J` toggle the reference side panel's collapsed width; the port's panel width is route-driven, so there is no state to flip | registry both (`index-D_gRoLXE`); dialog omits both | unbound — binding the chord to nothing would score the row without closing the divergence | `rust/parity/coverage-census-2026-12-05/hotkeys/ref-hotkey-registry-2026-12-06.json` | 2 |
| FU-48 | CLOSED | `Ctrl+K` toggles the command menu and the reference never shows it in its dialog | registry `Ctrl+k` (`index-D_gRoLXE`); dialog omits it | unified onto the parser as the toggle leg (`ctrl+k, meta+k`); modal omits it, matching the reference's visible surface | `rust/crates/front-app/src/command_menu.rs:684` | 1 |
| FU-49 | CLOSED | `Meta+K` is the one search chord the reference dialog teaches | registry `Meta+k` (`index-D_gRoLXE`); dialog shows `⌘K` as "Open search" | same toggle leg as FU-48, plus the modal row `("Open search","⌘K")` | `rust/crates/front-app/src/hotkeys.rs:263` | 1 |
| FU-50 | CLOSED | `Ctrl+O` / `Meta+O` were unbound: the reference registers them on its side-panel options dropdown | registry both (`SidePanelOptionsDropdown`); dialog omits both | bound on the panel footer — toggles the options menu open and shut | `rust/crates/front-app/src/side_panel.rs:568` | 2 |
| FU-51 | CLOSED | the help trigger: the reference registers the shifted-question pair and its own dialog omits a row for opening itself | registry `Shift+?` and `Meta+?` (`index-D_gRoLXE`); dialog omits both | `help_trigger_chord` is the pair only — the `shift+/` alternate the port used to carry is gone (measured above) and no self-referential modal row is listed | `rust/crates/front-app/src/record_index.rs:201` | 2 |
| FU-52 | CLOSED | `Shift+Enter` was unbound: the reference registers it as the table's up-leg alternate | registry `Shift+Enter` (`useCombinedFindManyRecords`); dialog omits it | the up leg is `ArrowUp, k, shift+Enter` and the activation chord refuses the shifted key, so one press cannot both open a row and move focus; modal omits it | `rust/crates/front-app/src/record_index.rs:205` | 1 |
| FU-53 | CLOSED | `Tab` / `Shift+Tab` were trapped by a raw key comparison, invisible to the registry leg | registry `Tab` (`useRegisterInputEvents`), `Shift+tab` / `Shift+Tab` (`TabListHeight`, `useCombinedFindManyRecords`); dialog omits them | `tab_trap_chord` (`tab, shift+tab`) gates both overlay focus rings; Ctrl+Tab now passes through to the browser, which the old raw gate swallowed | `rust/crates/front-app/src/hotkeys.rs:160` | 2 |
| FU-54 | CLOSED | select-all was bound but undocumented — the reference registers the pair and its dialog never lists it | registry `Ctrl+a` / `Meta+a` (`useCombinedFindManyRecords`); dialog omits both | bound on the grid (`ctrl+a, meta+a`), capped by `MAX_MERGE_RECORDS`; modal omits it | `rust/crates/front-app/src/record_index.rs:3733` | 2 |
| FU-55 | CLOSED | submit-on-enter was bound but undocumented for the same reason | registry `Ctrl+Enter` / `Meta+Enter` (`useCombinedFindManyRecords`, `TabListHeight`); dialog omits both | bound as the create-form submit chord (`ctrl+Enter, meta+Enter`); modal omits it | `rust/crates/front-app/src/record_index.rs:3740` | 2 |
| FU-56 | CLOSED | `Shift+X` extends a range selection, bound but undocumented | registry `Shift+x` (`useCombinedFindManyRecords`); dialog omits it | bound next to the single-row `x` leg (`grid_select_range`); modal omits it | `rust/crates/front-app/src/record_index.rs:3732` | 1 |
| FU-57 | CLOSED | the reference's `j` / `k` vim rows were partly registered outside the parser | registry `j` and `k` (`useCombinedFindManyRecords`); dialog omits both | down leg `ArrowDown, j` and up leg `ArrowUp, k, shift+Enter` — both alternates on the parser side | `rust/crates/front-app/src/record_index.rs:3739` | 2 |
| FU-58 | CLOSED | arrow-row navigation: taught by the reference dialog as "Move through list items ↑ or ↓" | registry `ArrowUp` / `ArrowDown` (`useCombinedFindManyRecords`); dialog shows both glyphs | both legs declared through the parser and the modal renders the pair as two chords with a bare `or` between them | `rust/crates/front-app/src/record_index.rs:205` | 2 |
| FU-59 | CLOSED | `Escape` walks filter, then query, then menu, on both surfaces | registry `Escape` (`Dropdown`, `DropdownMenuInnerSelect`, `FormRichTextFieldInput`); dialog shows `esc` twice (Table and Side Panel) | the close leg is now `HotkeySpec::parse("Escape")` in the menu and `grid_escape` on the grid; modal lists both esc rows | `rust/crates/front-app/src/command_menu.rs:687` | 1 |
| FU-60 | CEILING | `Shift+F` ("Mark as favourite") is the one glyph the reference dialog teaches that this batch cannot close | dialog shows `⇧F`; the captured registry never registers it (`KS-32`), and the action mutates the record | the port has no favourite control on a record row, so neither the binding nor the modal row can be proven against the reference: measuring the behaviour needs a write to the read-only reference | `rust/parity/coverage-census-2026-12-05/hotkeys/README.md:47` | 1 |
| FU-61 | CLOSED | the port's modal teaches no key the reference dialog omits | dialog glyphs: 9 unique across 3 groups | modal emits 3 groups / 8 rows — the taught set minus FU-60's row, with no extra vocabulary (`#modal-vs-dialog-shape` over-list count 0) | `rust/crates/front-app/src/hotkeys.rs:263` | 1 |
| FU-62 | OPEN-PLANE | the dialog's key-chip typography is proven on the reference and only from the stylesheet on the port | styles read off the opened dialog: row colour `display-p3 0.922`, heading `0.506` weight 600, keys `0.4`, `<kbd>` `Inter` weight 400, row height 24px, group gap 8px, keys gap 4px | the modal renders one `<kbd>` per chord token and the rules carry the same tokens (`--t-font-color-primary` / `-tertiary` / `-light`, `--t-spacing-1` / `-2`, the 24px row) — but no port-side live capture has read them back through a style engine, so the row is open on the plane, not on the shape | `rust/crates/front-app/assets/primitives.css:591` | 1 |

## Legs this lane did not close

- FU-42 / FU-44 are one root cause: the port's record table has no focused-cell state
  (`record_index.rs` moves focus between rows, not between cells), so the arrow and Delete legs have no
  subject. Closing them needs a cell-focus model, which is a product decision, not a chord.
- FU-47 needs a panel-width state the port does not keep; the reference's `Ctrl+J` collapses a resizable
  panel, the port's panel open/close follows the route.
- FU-60 is a ceiling rather than a row: the reference's own two surfaces disagree about `⇧F`, and the
  only way to see what it does is to favourite a record on the read-only reference.
- FU-62 is open on the plane, not the shape: the port's row vocabulary and markup are proven by the
  rendered group (`the_shortcuts_dialog_renders_the_reference_groups_and_close_control` and its four
  sibling pins), but the computed colour and geometry half needs a port-side browser capture against
  `primitives.css:591`, which this batch did not run.
- `#parser-blind-to-raw-listener` (`KS-37`) still reads 3 files with a raw keydown listener and no
  parser site — `auth_pages.rs:526` is the one outside this lane's file grant.

## Flip proof

Twelve requirements, one flip each: apply the flip, run the pin filtered by name, restore the file
byte-exactly (`restored=True` was asserted per flip, and the tree's diffstat after the suite is the
lane's own edit set). `rc=101` with `failed=1` is the flip biting. Logs under `/tmp/hk2-flip-*.log` and
`/tmp/hk2-flip2-*.log`.

| flip | target | pin | verdict |
|---|---|---|---|
| modal_row_open_search | drop the `("Open search","⌘K")` tuple | `the_dialog_lists_only_the_rows_the_reference_dialog_teaches` | BIT rc=101 |
| chord_tokens_split | make the glyph splitter emit one token for the whole chord | `a_chord_splits_into_one_token_per_modifier_glyph_and_the_key` | BIT rc=101 |
| alternate_separator | render the alternate separator as `/` instead of the word | `the_alternate_arrow_row_separates_its_two_chords` | BIT rc=101 |
| chord_role_img | drop `role="img"` from a chord | `each_taught_shortcut_renders_a_named_key_group` | BIT rc=101 |
| group_region_roles | drop `role="group"` and `aria-labelledby` | `the_shortcut_groups_are_addressable_regions_in_the_reference_order` | BIT rc=101 |
| ask_ai_chord_text | register the ask-AI leg under `?` instead of `@` | `the_registered_chords_answer_to_the_keys_the_reference_names` | BIT rc=101 |
| toggle_chord_text | register the toggle under `ctrl+j, meta+j` | `the_registered_chords_answer_to_the_keys_the_reference_names` | BIT rc=101 |
| panel_options_chord | register the panel options leg as `ctrl+p, meta+p` | `the_options_menu_chord_is_registered_on_both_modifier_families` | BIT rc=101 |
| row_activation_chord | drop the space alternate from the activation chord | `record_rows_activate_with_enter_and_space_keys` | BIT rc=101 |
| help_trigger_chord | accept `shift+/` as the help trigger | `the_help_trigger_is_the_pair_the_reference_registers` | BIT rc=101 |
| tab_trap_chord | register `tab` alone, dropping the shifted alternate | `the_focus_ring_chord_covers_both_tab_directions_only` | BIT rc=101 |
| grid_row_up_chord | drop `shift+Enter` from the up leg | `the_up_leg_carries_the_reference_alternates_and_the_down_leg_does_not` | BIT rc=101 |

Two of these needed a runner or pin fix before they could be judged, and both fixes are the reason the
leg is trustworthy now: the first pass filtered on a test name that does not exist (0 selected reads as
a green, not as a miss), and `alternate_separator` initially asserted the bare substring `or`, which the
class name `t-shortcuts-chord` already contains - so it passed against a flipped tree. The pin asserts
`>or<` plus a `!contains("/<")` negative instead.
