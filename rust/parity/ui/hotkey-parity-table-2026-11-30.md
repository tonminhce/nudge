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
| 26 | `x` → handleSelectRow (useRecordTableRowHotkeys) | **Ported** | record_index.rs grid keydown listener → `on_row_toggle` toggles the focused row; not gated on merge permission, per the measured upstream rule. |
| 27 | `Shift+x` → handleSelectRowWithShift | **Ported** | record_index.rs grid keydown listener → `on_select_range` selects from the first selected row to this row. |
| 28 | `ctrl/meta+Enter` → handleOpenRecordInSidePanel | **Ported** | record_index.rs row Enter activation opens the record route `/objects/{plural}/{id}` (side panel); ctrl/meta+Enter maps to the same destination. |
| 29 | `Enter` → handleEnterRow | Covered | record_index.rs:624 `row_keydown_activates`. |
| 30 | `Escape` → handleEscape (row) | **Ported** | record_index.rs grid keydown listener → `on_reset_selection`, drops the logical row focus and blurs the row. |
| 31 | `Backspace,Delete` → (RecordTableCellHotkeysEffect) | N/A | No inline cell editing. |
| 32 | `Enter` → (RecordTableCellHotkeysEffect) | N/A | Same. |
| 33 | `Escape` → (RecordTableCellHotkeysEffect) | N/A | Same. |
| 34 | `*` → handleAnyKey (RecordTableCellHotkeysEffect) | N/A | Same. |
| 35 | `ArrowUp` → (useRecordTableCellFocusHotkeys) | N/A | No cell focus grid. |
| 36 | `ArrowDown` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 37 | `ArrowLeft` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 38 | `ArrowRight` → (useRecordTableCellFocusHotkeys) | N/A | Same. |
| 39 | `ArrowUp, shift+Enter, k` → (useRecordTableRowFocusHotkeys) | **Ported** | record_index.rs grid keydown listener `grid_row_up` → moves the logical row focus up (clamped) and focuses the mounted row. |
| 40 | `ArrowDown, j` → (useRecordTableRowFocusHotkeys) | **Ported** | `grid_row_down` → moves the logical row focus down (clamped) and focuses the mounted row. |
| 41 | `ctrl+a, meta+a` → selectAllRows (useRecordTableSelectAllHotkeys) | **Ported** | `grid_select_all` → `on_select_all(!all_selected)`: a toggle, matching the measured upstream rule. |
| 42 | `Escape` → resetRecordSelection (RecordSelectionEscapeHotkeyEffect) | **Ported** | `on_reset_selection` clears `selected_records`; the row focus is dropped too. |
| 43 | `Enter` → (useDebouncedSetAndPersistViewName) | Covered | View forms submit on Enter (record_index.rs:2185, 2480). |
| 44 | `Escape` → (ObjectFilterDropdownOptionSelect) | N/A | Filters are an inline bar (record_index.rs:2286 filter form), no option-select dropdown. |
| 45 | `ctrl/meta+Enter` → (UpdateMultipleRecordsFooter) | N/A | No bulk-update-records surface. |
| 46 | `ctrl/meta+Enter` → (MergeRecordsFooter) | Open | Merge is a multi-stage dialog (record_index merge_open / record_merge.rs:721); ctrl/meta+Enter would need to trigger the current stage's primary action. Not wired this batch. |
| 47 | `Arrow L/U/D/R` → (RecordBoardHotkeyEffect) | **Ported** | record_views.rs:936 capture-phase window listener, page branch maps every bare arrow to move-down (kanban-hotkey-port-2026-12-01.md, step `page-arrow-right-while-unfocused`). |
| 48 | `Escape` → handleEscape (RecordBoardBodyEscapeHotkeyEffect) | Covered | record_views.rs:849 cancels the card move. |
| 49 | `ctrl+a, meta+a` → selectAllRecords (useRecordBoardSelectAllHotkeys) | **Ported** | Board selection state record_views.rs:505 (toggle semantics, both scopes); capture steps `ctrl-a-select-all` / `ctrl-a-toggle-off`. |
| 50 | `x` → handleSelectCard (useRecordBoardCardHotkeys) | **Ported** | record_views.rs:447 toggle on the focused card's record; capture step `card-x-select`. |
| 51 | `Shift+x` → handleSelectCardWithShift | **Ported** | Anchor range across column-major displayed ids record_views.rs:447; capture step `card-shift-x-extend`. |
| 52 | `Enter, ctrl/meta+Enter` → handleOpenRecordInSidePanel (card) | Covered | record_views.rs:836 (space/enter moves/activates the grabbed card). |
| 53 | `Escape` → handleEscape (card) | Covered | record_views.rs:849. |
| 54 | `ArrowLeft` → (useRecordBoardArrowKeysEffect) | Covered | record_views.rs:815. |
| 55 | `ArrowRight` → (useRecordBoardArrowKeysEffect) | Covered | record_views.rs:815. |
| 56 | `ArrowUp` → (useRecordBoardArrowKeysEffect) | **Ported** | Card-branch focus navigation record_views.rs:363 (clamps in column, keeps row across columns); capture steps `card-arrow-up*`. |
| 57 | `ArrowDown` → (useRecordBoardArrowKeysEffect) | **Ported** | Same branch; empty-column skip and edge fallback record_views.rs:316/397; capture steps `clamp-at-meeting-bottom`, `skip-empty-proposal-column`, `walk-off-edge-returns-first` in kanban-hotkey-port-2026-12-01.md. |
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

- Focus scope mirrors upstream: the grid bindings live in a document-level `keydown` listener that
  the record index owns, and they resolve the active row from the logical `focused_row` index that
  `j` / `k` / the arrow keys move — the same shape as upstream's focus stack entry
  `${recordTableId}-row-${rowIndex}`. The DOM focus follows the logical focus when the row is
  mounted.
- The listener stands down while an overlay is open (`front_ui::components::overlay_support::
  has_open_overlay`) and while the event target is an editable element
  (`command_menu::is_editable_event_target`), so dialogs, popovers, the command menu and typing in
  the search box keep the keyboard.
- Record selection is **not** gated on merge permission: the upstream measurement shows `x`
  selecting a record in a workspace where merge is unavailable, so the port keeps selection
  independent from the merge permission. The merge action itself stays gated.
- `ctrl/meta+a` toggles: when every visible row is selected it clears the selection, matching the
  upstream `useSelectAllRows` behaviour measured above.
- `Escape` clears the selection, drops the logical row focus and blurs the row, like upstream.
- `shift+x` uses the first selected visible row as the range anchor (Nudge does not track a
  last-focused row); the cap is `MAX_MERGE_RECORDS`.

## Measured upstream behaviour (reference, Twenty 2.61.0)

Captured live against `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only) with
`tools/hotkey-capture.mjs --mode reference` on the `People` view (`All People`, one row
`Bob Diaz`, columns Name/Emails/Created by/Company/Phones/Creation date/Job Title/Linkedin).

Upstream focus scopes this exercises: `j` / `k` / `ArrowUp` / `ArrowDown` are registered at
`PageFocusId.RecordIndex` (`RecordTableBodyFocusKeyboardEffect`), and `x` / `shift+x` /
`ctrl+meta+Enter` / `Enter` / `Escape` are registered per row with the row focus id
`${recordTableId}-row-${rowIndex}` (`RecordTableRowHotkeyEffect` → `useRecordTableRowHotkeys`).
The row focus is **logical**, not DOM focus: the browser's `activeElement` stays on `BODY` while
the focused row is marked with `data-focused="true"`.

| Step | Upstream result |
| --- | --- |
| load | no focused row, no selection (`All People · 1`) |
| `j` | row focus moves to index 0; DOM focus unchanged |
| `x` | row selected — the page header switches to `→ 1 selected` |
| `shift+x` | selection unchanged at 1 selected (range over a single record) |
| `ctrl+a` | selection **cleared** — select-all is a toggle: with every visible row selected it deselects them |
| `Escape` | row focus dropped (`data-focused` gone) and selection reset |
| `ArrowDown` | with no focused row, focus jumps to row 0 |
| `ArrowUp` | stays on row 0 — the row focus clamps, it does not wrap |
| `k` | stays on row 0 — same clamp |
| `x` | selection back to `→ 1 selected` |

Two upstream rules this measurement settles, both applied to the port:

- Record selection is **not** gated on merge permission; `x` selects a record in a workspace where
  merge is unavailable.
- `ctrl+a` is a **toggle**, not "select all".

## Verification (browser) — measured on both sides

Harness: `rust/tools/hotkey-capture.mjs` (new; a self-contained CDP driver that sends real key
events with modifiers, signs in through the reference welcome gate, and records the selection
count, the checked checkboxes, the focused row and the raw key per step). Chrome for Testing only.

- Reference: `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (read-only) — capture
  `rust/parity/ui/hotkey-capture-reference-2026-12-01.json`.
- Port: a second `nudge-server` with `NUDGE_FRONTEND_DIST` pointed at the branch trunk bundle —
  capture `rust/parity/ui/hotkey-capture-port-2026-12-01.json`.

Both runs drive the same `People` view with the same upstream names (`All People`, one row
`Bob Diaz`) and the same ten-step sequence. Measured side by side:

| Step | Reference (Twenty 2.61.0) | Port (feature/hotkeys) | Same |
| --- | --- | --- | --- |
| load | no selection, no focused row | no selection, no focused row | yes |
| `j` | focused row 0 | focused row 0 | yes |
| `x` | `1 selected` | `1 selected` | yes |
| `shift+x` | `1 selected` | `1 selected` | yes |
| `ctrl+a` | selection cleared (toggle) | selection cleared (toggle) | yes |
| `Escape` | selection cleared, row focus dropped | selection cleared, row focus dropped | yes |
| `ArrowDown` | focused row 0 | focused row 0 | yes |
| `ArrowUp` | focused row 0 (clamped) | focused row 0 (clamped) | yes |
| `k` | focused row 0 (clamped) | focused row 0 (clamped) | yes |
| `x` | `1 selected` | `1 selected` | yes |

The `checked` column differs (reference `0`, port `1`): Nudge renders the selection as a real
`<input type="checkbox">` inside the row, Twenty does not. The selection itself — the `1 selected`
counter, the focus index and the key that produced it — is identical on both sides.

### Remaining limits

- The port clamps the row focus like upstream, but when the target row is outside the mounted
  virtualised window only the logical index moves; upstream also scrolls the row into view.
- The port skips every grid shortcut while the event target is an editable element. Upstream lets
  the page-scope `j` / `k` bindings fire inside inputs (`enableOnFormTags` defaults to true); Nudge
  protects typing in the search box instead.

Reproduce:

```
cd rust
(cd crates/front-app && trunk build)
set -a; source /tmp/nudge-server.env; set +a
NODE_PORT=3079 SERVER_URL=http://127.0.0.1:3079 FRONTEND_URL=http://localhost:3079 \
  NUDGE_FRONTEND_DIST=$PWD/crates/front-app/dist SKIP_MIGRATIONS=true \
  ~/.cargo-shared-target/debug/nudge-server &
CHROME_BIN="$HOME/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" \
  node tools/hotkey-capture.mjs --mode nudge --origin http://127.0.0.1:3079 \
    --creds /tmp/nudge-parity-creds.json --route /objects/people \
    --out parity/ui/hotkey-capture-port-2026-12-01.json
```

The reference creds file (`/tmp/nudge-ref-parity-creds.json`, mode 0600) holds only
`origin`, `email` and `password`; the password is never printed and the reference database stays
read only.
