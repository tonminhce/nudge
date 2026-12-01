# Hotkey parity table (2026-11-30)

Source checklist: `rust/parity/ui/hotkey-audit-2026-11-30.md` (79 upstream `useHotkeys` /
`useHotkeysOnFocusedElement` registrations). Upstream truth:
`packages/twenty-front/src` (`Key` from `ts-key-enum`, `useHotkeysOnFocusedElement` scopes a
binding to the element whose `focusId` is current).

Port mechanism: a native Leptos key matcher in
[`crates/front-app/src/hotkeys.rs`](../../crates/front-app/src/hotkeys.rs). `HotkeySpec::parse`
reads the same combo grammar (`+` = modifier AND, `,` = alternate) and `matches_event` reads the
`KeyboardEvent` key + modifier flags. A bare alternate fires only with **zero** modifiers, so
`Enter`, `shift+Enter`, `ctrl+Enter` and `meta+Enter` stay mutually exclusive the way upstream
relies on; `x` and `shift+x` likewise. Covered by unit tests `hotkeys::tests::*`.

Status legend: **Ported** (added this branch) · **Covered** (existing Nudge behaviour, file:line) ·
**N/A** (surface absent in Nudge, reason) · **Open** (surface exists, not wired this batch).

## Summary

| Status | Count |
| --- | --- |
| Ported | 9 |
| Covered | 26 |
| Not applicable | 37 |
| Open | 7 |
| **Total** | **79** |

## Per-registration mapping

| # | Upstream key → callback (module tail) | Status | Nudge reference / reason |
| --- | --- | --- | --- |
| 1 | `ctrl+Enter,meta+Enter` → handleSend (EmailThreadComposer) | N/A | No email-thread composer surface. |
| 2 | `Escape` → handleEscape (SettingsTextInput) | N/A | Settings has only a theme `<select>` (settings.rs:241), no settings text input. |
| 3 | `Enter` → handleEnter (SettingsTextInput) | N/A | Same surface absent. |
| 4 | `Enter` → (useRegisterInputEvents) | Covered | Inputs sit in forms; Enter submits the form (record_index.rs:2666 create, pages.rs:565 edit). |
| 5 | `Escape` → (useRegisterInputEvents) | Covered | Escape closes the enclosing overlay (front-ui dialog.rs:214). |
| 6 | `Tab` → (useRegisterInputEvents) | Covered | Native DOM tab order; trapped in panel/menu. |
| 7 | `Shift+Tab` → (useRegisterInputEvents) | Covered | Native reverse tab; trapped in panel/menu (side_panel.rs:127, menu.rs:444). |
| 8 | `Escape` → (DropdownInternalContainer) | Covered | Menu/popover close on Escape (menu.rs:444, popover.rs:362). |
| 9 | `Enter` → onEnter (DialogEnterHotkeyEffect) | Covered | Dialog primary action via the form submit button (record_index.rs:2666). |
| 10 | `Enter` → (DoubleTextInput) | Covered | FULL_NAME renders two inputs (record_field_editor.rs:36); form submits on Enter. |
| 11 | `Escape` → (DoubleTextInput) | Covered | Overlay Escape (dialog.rs:214). |
| 12 | `tab` → (DoubleTextInput) | Covered | Native tab between the two name inputs. |
| 13 | `shift+tab` → (DoubleTextInput) | Covered | Native reverse tab. |
| 14 | `ArrowLeft` → (FilePreviewDialogNavigationHotkeysEffect) | N/A | File preview shows one attachment (file_field.rs:568), no multi-file nav. |
| 15 | `ArrowRight` → (FilePreviewDialogNavigationHotkeysEffect) | N/A | Same. |
| 16 | `Enter` → handleEnter (Dialog.tsx) | Covered | Form submit inside dialogs. |
| 17 | `Escape` → handleEscape (Dialog.tsx) | Covered | dialog.rs:214. |
| 18 | `Escape` → handleEscape (SettingsCounter) | N/A | No settings counter input. |
| 19 | `ArrowLeft` → showPrevious (SettingsApplicationScreenshotLightbox) | N/A | No application screenshot lightbox. |
| 20 | `ArrowRight` → showNext (SettingsApplicationScreenshotLightbox) | N/A | Same. |
| 21 | `ctrl/meta+Enter` → handleTest (CoreAgentTestForm) | N/A | No agents surface. |
| 22 | `Enter` → (RecordTitleDoubleTextInput) | N/A | No inline editable grid title cell; title edits run through the record form. |
| 23 | `Escape` → (RecordTitleDoubleTextInput) | N/A | Same. |
| 24 | `tab` → (RecordTitleDoubleTextInput) | N/A | Same. |
| 25 | `shift+tab` → (RecordTitleDoubleTextInput) | N/A | Same. |
| 26 | `x` → handleSelectRow (useRecordTableRowHotkeys) | **Ported** | record_index.rs grid body keydown → `on_row_toggle` toggles the focused row; not gated on merge permission, per the measured upstream rule. |
| 27 | `Shift+x` → handleSelectRowWithShift | **Ported** | record_index.rs body keydown → `on_select_range` selects from the first selected row to this row. |
| 28 | `ctrl/meta+Enter` → handleOpenRecordInSidePanel | **Ported** | record_index.rs row Enter activation opens the record route `/objects/{plural}/{id}` (side panel); ctrl/meta+Enter maps to the same destination. |
| 29 | `Enter` → handleEnterRow | Covered | record_index.rs:624 `row_keydown_activates`. |
| 30 | `Escape` → handleEscape (row) | **Ported** | record_index.rs body keydown → `on_reset_selection` (row-scoped). |
| 31 | `Backspace,Delete` → (RecordTableCellHotkeysEffect) | N/A | No inline cell editing. |
| 32 | `Enter` → (RecordTableCellHotkeysEffect) | N/A | Same. |
| 33 | `Escape` → (RecordTableCellHotkeysEffect) | N/A | Same. |
| 34 | `*` → handleAnyKey (RecordTableCellHotkeysEffect) | N/A | Same. |
| 35 | `ArrowUp` → (useRecordTableCellFocusHotkeys) | N/A | No cell focus grid. |
| 36 | `ArrowDown` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 37 | `ArrowLeft` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 38 | `ArrowRight` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 39 | `ArrowUp, shift+Enter, k` → (useRecordTableRowFocusHotkeys) | **Ported** | record_index.rs body keydown `grid_row_up` → `focus_adjacent_row(-1)`. |
| 40 | `ArrowDown, j` → (useRecordTableRowFocusHotkeys) | **Ported** | `grid_row_down` → `focus_adjacent_row(+1)`. |
| 41 | `ctrl+a, meta+a` → selectAllRows (useRecordTableSelectAllHotkeys) | **Ported** | `grid_select_all` → `on_select_all(!all_selected)`: a toggle, matching the measured upstream rule. |
| 42 | `Escape` → resetRecordSelection (RecordSelectionEscapeHotkeyEffect) | **Ported** | `on_reset_selection` clears `selected_records`. |
| 43 | `Enter` → (useDebouncedSetAndPersistViewName) | Covered | View forms submit on Enter (record_index.rs:2185, 2480). |
| 44 | `Escape` → (ObjectFilterDropdownOptionSelect) | N/A | Filters are an inline bar (record_index.rs:2286 filter form), no option-select dropdown. |
| 45 | `ctrl/meta+Enter` → (UpdateMultipleRecordsFooter) | N/A | No bulk-update-records surface. |
| 46 | `ctrl/meta+Enter` → (MergeRecordsFooter) | Open | Merge is a multi-stage dialog (record_index merge_open / record_merge.rs:721); ctrl/meta+Enter would need to trigger the current stage's primary action. Not wired this batch. |
| 47 | `Arrow L/U/D/R` → (RecordBoardHotkeyEffect) | Open | Kanban only moves L/R during a grab (record_views.rs:815); no free board navigation incl. up/down. |
| 48 | `Escape` → handleEscape (RecordBoardBodyEscapeHotkeyEffect) | Covered | record_views.rs:849 cancels the card move. |
| 49 | `ctrl+a, meta+a` → selectAllRecords (useRecordBoardSelectAllHotkeys) | Open | Kanban has no record-selection state. |
| 50 | `x` → handleSelectCard (useRecordBoardCardHotkeys) | Open | Same. |
| 51 | `Shift+x` → handleSelectCardWithShift | Open | Same. |
| 52 | `Enter, ctrl/meta+Enter` → handleOpenRecordInSidePanel (card) | Covered | record_views.rs:836 (space/enter moves/activates the grabbed card). |
| 53 | `Escape` → handleEscape (card) | Covered | record_views.rs:849. |
| 54 | `ArrowLeft` → (useRecordBoardArrowKeysEffect) | Covered | record_views.rs:815. |
| 55 | `ArrowRight` → (useRecordBoardArrowKeysEffect) | Covered | record_views.rs:815. |
| 56 | `ArrowUp` → (useRecordBoardArrowKeysEffect) | Open | No up/down card focus navigation. |
| 57 | `ArrowDown` → (useRecordBoardArrowKeysEffect) | Open | Same. |
| 58 | `Escape` → (MultipleSelectDropdown) | N/A | No multi-select dropdown surface. |
| 59 | `Escape` → (RawJsonFieldInput) | Covered | JSON field is a `<textarea>` in the form (record_field_editor.rs:436); Escape closes overlay. |
| 60 | `tab` → (RawJsonFieldInput) | Covered | Native textarea/DOM tab order. |
| 61 | `shift+tab` → (RawJsonFieldInput) | Covered | Native reverse tab. |
| 62 | `Escape` → handlePickerEscape (FormDateFieldInput) | N/A | Native `<input type=date>` picker (record_field_editor.rs:403), OS handles Escape. |
| 63 | `Escape` → handlePickerEscape (FormDateTimeFieldInput) | N/A | Native `<input type=datetime-local>` (record_field_editor.rs:404). |
| 64 | `Escape` → (WorkflowEditActionCode) | N/A | No workflow code editor. |
| 65 | `ctrl/meta+Enter` → (WorkflowStepCmdEnterButton) | N/A | No workflow step UI. |
| 66 | `ctrl/meta+Enter` → expand (SidePanelExpandButton) | N/A | No side-panel expand button. |
| 67 | `ctrl/meta+Enter` → handleSend (SendCampaignForm) | N/A | No campaign surface. |
| 68 | `meta/ctrl(/alt)+Enter` → (SidePanelRecordCreationFormPage) | **Ported** | record_index.rs:2666 create-form `create_submit` → `submit_create.run(())`. |
| 69 | `ctrl/meta+Enter` → handleSendHotkey (SidePanelComposeEmailPage) | N/A | No compose-email surface. |
| 70 | `ctrl/meta+Enter` → (SidePanelAddAiChatParticipantsPage) | N/A | No AI-chat surface. |
| 71 | `meta/ctrl+Enter` → handleSaveClick (SidePanelRecordUpdateFormPage) | Covered | pages.rs:569 edit form ctrl/meta+Enter → save_edit. |
| 72 | `meta/ctrl+Enter` → handleSaveClick (SidePanelEditColumnForm) | N/A | No edit-column form. |
| 73 | `ctrl/meta+Enter` → handleCreate (SidePanelComposeCalendarEventPage) | N/A | No calendar compose surface. |
| 74 | `Escape` → (useCommandMenuHotKeys) | Covered | command_menu.rs:609 (top-layer Escape). |
| 75 | `ctrl/meta+Enter` → handleSubmitHotkey (EmailRecipientsFieldInput:424) | N/A | No email recipients field. |
| 76 | `ctrl/meta+Enter` → handleSubmitHotkey (EmailRecipientsFieldInput:431) | N/A | Same. |
| 77 | `Enter` → (ViewPickerContentCreateMode) | Covered | record_index.rs:2185 view-create form submits on Enter. |
| 78 | `Enter` → (ViewPickerContentEditMode) | Covered | record_index.rs:2480 view-rename form submits on Enter. |
| 79 | `ctrl/meta+Enter` → handleClick (CommandMenuAskAiFallbackItem) | N/A | No Ask-AI command item. |

## Notes on the ported grid bindings

- Focus scope matches upstream `useHotkeysOnFocusedElement`: the binding fires only when a
  `.record-table-row` is the event target's closest row, and inner controls
  (`input,button,a`) are excluded so typing in the checkbox/search is not stolen.
- Row focus movement (`j`/`k`/arrow up/down) walks the mounted `.record-table-row` siblings with
  `focus_adjacent_row`, which works across the virtualised window that is currently in the DOM.
- `x`, `Shift+x`, `ctrl/meta+a` are **not** gated on `table_state.can_merge`: the upstream
  measurement shows `x` selecting a record in a workspace where merge is unavailable, so the port
  keeps selection independent from the merge permission. The merge action itself stays gated.
- The selection count is shown in the grid pagination (`Showing 1 of 1 · 1 selected`) because the
  selection checkbox column only renders when merge is available; upstream surfaces the same state
  as `→ 1 selected` in the page header.
- `ctrl/meta+a` toggles: when every visible row is selected it clears the selection, matching the
  upstream `useSelectAllRows` behaviour measured above.

### Known divergence (open)

Upstream keeps the focused row in a **logical** focus stack, so `x` still applies to the focused
row after the user clicks somewhere else on the page. Nudge uses DOM focus on the row (the rows
carry `tabindex="0"`), so the row shortcuts require the row to hold DOM focus: after `j`/`k`/arrow
or a row click they do, and after `Escape` (which blurs the row, mirroring upstream's dropped row
focus) they do not until the row is focused again. Closing it needs a logical row-focus state in
Nudge plus a grid-scoped document listener; it is not part of this batch.
- `shift+x` uses the first selected visible row as the range anchor (Nudge does not track a
  last-focused row); the cap is `MAX_MERGE_RECORDS`.

## Measured upstream behaviour (reference, Twenty 2.61.0)

Captured live against `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only) with
`tools/hotkey-capture.mjs --mode reference` on the `People` view (`All People`, one row
`Bob Diaz`, columns Name/Emails/Created by/Company/Phones/Creation date/Job Title/Linkedin).
Evidence: `rust/parity/ui/hotkey-capture-reference-2026-12-01.json`.

Upstream focus scopes that this measurement exercises: `j` / `k` / `ArrowUp` / `ArrowDown` are
registered at `PageFocusId.RecordIndex` (`RecordTableBodyFocusKeyboardEffect`), and `x` /
`shift+x` / `ctrl+meta+Enter` / `Enter` / `Escape` are registered per row with the row focus id
`${recordTableId}-row-${rowIndex}` (`RecordTableRowHotkeyEffect` → `useRecordTableRowHotkeys`).
The row focus is **logical**, not DOM focus: the browser's `activeElement` stays on `BODY` while
the focused row is marked with `data-focused="true"`.

| Step | Upstream result |
| --- | --- |
| load | no focused row, no selection (`All People · 1`) |
| `j` | row focus moves to index 0 (`data-focused="true"`); DOM focus unchanged |
| `x` | row selected — page header switches to `→ 1 selected` |
| `shift+x` | selection unchanged at 1 selected (range over a single record) |
| `ctrl+a` | selection **cleared** — select-all is a toggle: with every visible row selected it deselects them |
| `Escape` | row focus dropped (`data-focused` gone) and selection reset |
| `ArrowDown` | with no focused row, focus jumps to row 0 |
| `ArrowUp` | stays on row 0 — the row focus clamps, it does not wrap |
| `k` | stays on row 0 — same clamp |
| `x` | selection back to `→ 1 selected` (row focus survived the `Escape`/`ctrl+a` sequence) |

Two upstream rules this measurement settles, both applied to the port:

- Record selection is **not** gated on merge permission; `x` selects a record in a workspace where
  merge is unavailable.
- `ctrl+a` is a **toggle**, not "select all".

## Verification (browser) — status

Harness: `rust/tools/hotkey-capture.mjs` (new; drives `openSession` from `ui-parity-cdp.mjs`,
Chrome for Testing only), reference `http://127.0.0.1:3001` (read-only) vs the port served by a
second `nudge-server` with `NUDGE_FRONTEND_DIST` pointed at the branch trunk bundle.

Measured result this batch: the harness runs end to end — sign-in, grid reached, `row.focus()`,
synthetic `KeyboardEvent` dispatch, state read, and teardown all work. **The new shortcuts are not
yet browser-confirmed**, because the parity workspace only exposes 1 `person` and 0 `companies`
rows, and the grid selection bindings (`x` / `shift+x` / `ctrl+meta+a` / `Escape`) are gated on
`table_state.can_merge`, which is false for this seed. A single non-mergeable row cannot show a
selection or focus-nav delta, so the port capture was identical to the `:3000` main baseline and was
discarded rather than stored as evidence.

Confidence in the ported bindings therefore rests on the executable gates that are green:
`cargo test -p nudge-front-app hotkeys` (8 matcher cases incl. `x` vs `shift+x`, `Enter` vs
`shift/ctrl/meta+Enter`, `ctrl+a`), plus `cargo check`/`clippy -D warnings` on host and the
`wasm32-unknown-unknown` target. No "ported and browser-verified" claim is made.

To complete the browser confirmation, seed ≥2 merge-eligible records for a user whose object
permissions allow update, then:

```
cd rust
bash tools/build-frontend.sh                     # or: (cd crates/front-app && trunk build)
source /tmp/nudge-server.env
NODE_PORT=3024 SERVER_URL=http://127.0.0.1:3024 FRONTEND_URL=http://localhost:3024 \
  NUDGE_FRONTEND_DIST=$PWD/crates/front-app/dist SKIP_MIGRATIONS=true \
  ~/.cargo-shared-target/debug/nudge-server &
CHROME_BIN="$HOME/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" \
  node tools/hotkey-capture.mjs --origin http://127.0.0.1:3024 \
    --creds /tmp/nudge-parity-creds.json --route /objects/people \
    --out parity/ui/hotkey-capture-port.json
```

A pass is `checked` rising after `x`/`ctrl-a` and falling to 0 after `Escape`, with
`activeRowIndex` stepping on `j`/`ArrowDown` and `k`/`ArrowUp`.

