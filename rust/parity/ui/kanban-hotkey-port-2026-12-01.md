# Kanban board hotkeys — port evidence (2026-12-01)

Branch `feature/kanban-hotkeys`. Closes table rows 47, 49, 50, 51, 56, 57 from
`hotkey-parity-table-2026-11-30.md`. Row 46 (merge dialog) belongs to the records lane.

## Upstream semantics used as the port reference

The live reference workspace on `http://127.0.0.1:3001` holds 25 views and zero KANBAN
views (`getViews`, read-only metadata query, 2026-12-01). Creating one would write to the
reference database, which the lane rules forbid, so the board behaviors were ported from
Twenty 2.61.0 source instead of a live reference capture:

- `RecordBoardHotkeyEffect.tsx:19-49` — page scope: all four arrows call `move('down')`;
  `ctrl+a`/`meta+a` select-all.
- `useRecordBoardArrowKeysEffect.ts:11-25` — card scope: Left/Right/Up/Down → `move(direction)`.
- `useRecordBoardCardNavigation.ts:35-88` — `move`: horizontal keeps the row index (clamped to
  the target column length) and skips empty columns, walking off the edge falls back to
  `focusFirstAvailableRecord`; vertical clamps inside the column; from no focus any direction
  selects the first non-empty column, row 0.
- `useRecordBoardCardHotkeys.ts:20-45` — `x` / `shift+x` toggle the focused card's record;
  `Escape` unfocuses and resets the selection; card effect mounts only while the card holds
  focus (`RecordBoardCardContextProvider.tsx:87`).
- `useToggleRecordSelection.ts:28-71` — plain toggle sets anchor = head = record; shift extends
  from the anchor across the flattened displayed ids (columns before rows), deselects previously
  added ids outside the new span and keeps the anchor.
- `useSelectAllRecords.ts:14-38` / `allRecordsSelectedStatusComponentSelector.ts:9-21` —
  select-all is a toggle: when every selectable record is selected it resets, otherwise it
  unions all ids and clears the range.

The lane brief named `useRecordBoardCardFocusEffect`; no such hook exists upstream — focus
tracking lives in `useFocusedRecordBoardCard.ts` / `useActiveRecordBoardCard.ts`.

## Port implementation

- `record_views.rs:293-516` — `BoardNavigation`, `BoardCardIndex`, `first_available_board_card`,
  `move_board_card_horizontally` (`:316`), `move_board_card_vertically` (`:363`),
  `move_board_card_focus` (`:397`), `board_displayed_record_ids` (`:438`),
  `toggle_board_record_selection` (`:447`), `select_all_board_records` (`:505`).
- `record_views.rs:936-1091` — window capture-phase keydown listener (mirrors the page-scoping
  of `record_index.rs:1704`): card branch when the event target is inside `.record-kanban-card`
  (rows 50/51/56/57 + card Escape), page branch otherwise (rows 47/49). Bails while a grab move
  is in flight so the existing keyboard-grant flow keeps rows 48/52/53/54/55.
- `record_views.rs:1197-1203` — cards carry `data-kanban-card="{col}-{row}"`, `data-record-id`,
  `data-selected`, `data-focused`; `on:focus` seeds the logical focus index.
- `hotkeys.rs:168` — `focus_board_card` moves DOM focus and scrolls the card into view
  (upstream `RecordBoardScrollToFocusedCardEffect.tsx:8-26`).
- `assets/style.css:554-555` — selected `accent.quaternary`, focused `background.tertiary`
  (upstream `RecordCard.tsx` styled rules).

## Measured on the port build

Harness `rust/tools/kanban-hotkey-capture.mjs` (CDP, real key events with modifiers; seeds a
private KANBAN view grouped by `stage` in a freshly signed-up workspace on a dedicated
nudge-server, database `nudge_kanban_hotkeys_lane` on port 5444 — the shared
`nudge_ui_parity` database was not touched). Full log:
`kanban-hotkey-capture-port-2026-12-01.json` (30 steps). Columns seeded: NEW 3 cards,
SCREENING 2, MEETING 2, PROPOSAL 0, CUSTOMER 0.

| Step | Result | Upstream rule |
| --- | --- | --- |
| page ArrowRight while unfocused | focus 0-0 | page effect: any arrow = move down; no focus → first available |
| card ArrowDown ×2 from 0-0 | 0-1, 0-2 | vertical inside column |
| card ArrowDown at 0-2 (bottom) | stays 0-2 | clamp |
| card ArrowUp ×2 from 0-2 | 0-1, 0-0 | vertical, clamped at top |
| card ArrowRight from 0-1 | 1-1 | horizontal keeps row |
| card ArrowRight from 1-1 | 2-1 | skips empty PROPOSAL |
| card ArrowLeft from 1-1 | 0-1 | horizontal keeps row |
| card ArrowRight from 2-0 (walk off edge) | 0-0 | focusFirstAvailableRecord |
| x on 0-1 | 1 selected | toggle + anchor |
| ArrowUp, shift+x | 2 selected (0-0…anchor) | range from anchor across displayed ids |
| x at anchor again | 1 selected (range retracts to anchor) | toggle deselects |
| ctrl+a | 7 selected | select all |
| ctrl+a again | 0 selected | toggle resets |
| Escape | focus cleared, 0 selected | unfocus + reset selection |

Unit coverage: 9 tests in `record_views.rs` (`board_*`) for navigation, flattening, shift ranges
and select-all toggle; `cargo test -j 2 -p nudge-front-app` → 198 passed.

## Reproduce

```
cd rust
(cd crates/front-app && trunk build)
PGPASSWORD=postgres createdb -h 127.0.0.1 -p 5444 -U postgres <private-db-name>
set -a; source /tmp/nudge-server.env; set +a
PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/<private-db-name> \
  NODE_PORT=3079 SERVER_URL=http://127.0.0.1:3079 FRONTEND_URL=http://localhost:3079 \
  NUDGE_FRONTEND_DIST=$PWD/crates/front-app/dist ~/.cargo-shared-target/debug/nudge-server &
CHROME_BIN="$HOME/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing" \
  node tools/kanban-hotkey-capture.mjs --base http://127.0.0.1:3079 \
    --out parity/ui/kanban-hotkey-capture-port-2026-12-01.json
```

## Open items

- Board selection is state + styling only; the reference shows a selection footer on the board
  (`UpdateMultipleRecordsFooter` / merge footer), which the port does not render for kanban.
  Row 46 (merge dialog) stays open with the records lane.
- The port's page-level arrow handler only runs when no board card has DOM focus; once focus is
  on a card the card branch takes over (same precedence as upstream's focused-element binding).
- Upstream clamps vertical movement per column and keeps the row index horizontally; measured
  above. It also scrolls the focused card into view (`focus_board_card`), unmeasured here on a
  short board.
