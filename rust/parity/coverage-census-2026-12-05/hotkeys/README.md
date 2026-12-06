# KS-1 hotkey tier — reference bundle enumeration + port source inventory

Filed by the coverage census lane on 2026-12-06 in response to coordinator commit
`766244e0` ("KS-1: the hotkey tier is scored by no instrument and its captures are
five days stale") inside the `coordinator-rows` block of `rust/UI_PARITY.md`.

## What this tier was measured FROM

Prior to this pass the whole hotkey tier survived in three places, none of them a
canonical-batch instrument:

- `rust/UI_PARITY.md:1820` pins an `aria-keyshortcuts="Space ArrowLeft ArrowRight
  Enter Escape"` value on the reference kanban card (as of `record_views.rs:1309`
  on main the PORT string has grown to eleven tokens, so the pin is stale).
- `rust/parity/ui/hotkey-capture-{port,reference}-2026-12-01.json` and
  `hotkey-parity-table-2026-11-30.md` — captures 5 days old, never re-run.
- `rust/crates/front-app/src/hotkeys.rs::SHORTCUT_GROUPS` — the port's own
  3-group / 8-row help modal (Table, Side Panel, General).

No generated block scores any of these. A regression that removes a hotkey
handler would pass a batch gate green.

## Method

### Reference side — bundle extraction, read-only GET against :3001

1. `curl http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/` returns the reference
   shell HTML (103 235 bytes, Vite build). All `<link rel="modulepreload"
   href="/assets/…">` names give 966 unique JS chunks.
2. `curl` each chunk (12 MB total) into `/tmp/cc-hk/chunks/` — no writes to the
   reference, no `POST`, no mutation. This is a read-only GET.
3. `enum-ref-hotkeys.py` scans every chunk for `keys:[…]` and
   `useGlobalHotkeys({keys:…})` / `useHotkeysOnFocusedElement({keys:…})`
   call sites, expands ts-key-enum references (`Ot.Key.Control` → `Ctrl`),
   template literals (`${Ot.Key.Control}+${Ot.Key.Enter}` → `Ctrl+Enter`),
   and normalises modifier case.
4. Output: `ref-hotkey-registry-2026-12-06.json` — 31 unique combos across 99
   registration sites, keyed by combo with the chunk(s) that registered them.

### Reference side — the shipped shortcut dialog (from `index-D_gRoLXE.js`)

`grep 'shortcuts:\[' /tmp/cc-hk/chunks/index-D_gRoLXE.js` surfaces 3 arrays the
shell uses to render the shortcut dialog:

| array  | heading id  | rows (rendered key glyphs)                       |
| ------ | ----------- | ------------------------------------------------ |
| `Lte`  | `Weq9zb`    | `Mod+K`, `Shift+F`                               |
| `kte`  | `uVg8dY`    | `esc`, `⌫` (Backspace), `↑` / `↓`, `↵` (Enter)  |
| `Mte`  | `4hJhzz`    | `→`, `←`, `esc`                                  |

Nine rows total, in three groups. The 12 Lingui hashed message ids for headings
and labels resolve through an external catalog the shell fetches at runtime; the
`en-US-BoHqetsm.js` chunk is a `dateLocaleState` only (5 769 bytes), so this
census does NOT decode them from the bundle alone. Semantic labels for those 12
ids need either a browser snapshot of the opened dialog or a fetch of the app's
Lingui `messages_en` catalog at the runtime path.

### Port side — inventory from source (grep, no build)

Three mechanisms declare hotkeys on the port; the reference only has (a):

| mechanism                                | file:line                          | combos declared                                                    |
| ---------------------------------------- | ---------------------------------- | ------------------------------------------------------------------ |
| (a) help modal (SHORTCUT_GROUPS)         | `hotkeys.rs:199-218`               | `↓/j`, `↑/k`, `x`, `⌘A`, `esc`, `⌘K`, `⇧/` — 8 rows / 3 groups     |
| (b) `HotkeySpec::parse` call sites       | `record_index.rs:3617, 3699-3705`; `record_views.rs:1036-1039` | `shift+?, shift+/`, `x`, `shift+x`, `ctrl+a, meta+a`, `Escape`, `ArrowUp, k`, `ArrowDown, j`, `ctrl+Enter, meta+Enter` — 8 parse sites |
| (c) raw keydown handler                  | `command_menu.rs:711`              | `(meta||ctrl) && 'k'` — Cmd+K/Ctrl+K, hand-rolled outside the parser |
| (d) aria-keyshortcuts attribute          | `record_views.rs:1309`             | `Space Enter Escape ArrowLeft ArrowRight ArrowUp ArrowDown x shift+x ctrl+a meta+a` — 11 tokens |

## Cross-check the reference registry (31) against the port inventory

Canonical port combos from (a)+(b)+(c): `x`, `shift+x`, `ctrl+a`, `meta+a`,
`Escape`, `ArrowUp`, `ArrowDown`, `k`, `j`, `ctrl+Enter`, `meta+Enter`,
`shift+?`, `shift+/`, `ctrl+k`, `meta+k`, `Enter` (aria-only).
Port-only: `Space`, `ArrowLeft`, `ArrowRight` — appear ONLY in `aria-keyshortcuts`
(`record_views.rs:1309`), NOT in any `HotkeySpec::parse` site or the raw handler.

Reference combos absent from the port's declared list: `/`, `@`, `Backspace`,
`Delete`, `Ctrl+j`, `Meta+j`, `Ctrl+o`, `Meta+o`, `Meta+?`, `Shift+Enter`,
`Shift+Tab`, `Shift+tab`, `Tab`, `tab`.

Combos on both sides: `x`, `Shift+x`, `Ctrl+a`, `Meta+a`, `Escape`, `ArrowUp`,
`ArrowDown`, `Enter`, `Ctrl+Enter`, `Meta+Enter`, `j`, `k`, `Ctrl+k`, `Meta+k`,
`Shift+?`, `ArrowLeft`, `ArrowRight` (aria-only on the port).

## What this changes for the ledger

`ledger-rows.md` gained 12 new rows (KS-1a..KS-1l) under the `KS-1` heading —
one per meaningful divergence class, not one per combo, so a fold can score
them against a future `hotkey-surface-diff` instrument. The row family shape
is proposed in the same file under `## KS-1 row family proposal` and mirrors
the DT-style counting rules:

- Every generated row keyed `hotkey-<action-slug>`.
- Two sides must each produce a `DOM/state delta` string (e.g. `focus_row: -1 → 0`,
  `checked: 0 → 1`, `panel: closed → open`, `dialog: none → open (9 rows)`),
  not just "listener attached".
- A regression (port stops opening the command menu on `Cmd+K`) fails the row,
  not the surrounding prose.

## Caveats this census carries

- Reference dialog semantic labels require a runtime catalog fetch or browser
  probe of the OPENED dialog; the bundle alone yields hashed ids for 12 strings.
  Filed as `KS-1a` (open) so the fold that lands the `hotkey-surface-diff`
  instrument must close it with a browser snapshot, not prose.
- Port's `Space` `ArrowLeft` `ArrowRight` in `aria-keyshortcuts` (d) are declared
  but not installed by (a)/(b)/(c). The card is focusable, but pressing Space or
  an arrow on it is unhandled in the port today. Filed as `KS-1c`.
- `Meta+?` is in the reference registry (from `index-D_gRoLXE.js`) but not in
  the port's `SHORTCUT_GROUPS` help modal — port registers `shift+?, shift+/`
  (record_index.rs:3617). Different combos on either side of the same action.
  Filed as `KS-1d`.
- Port's help modal lists `⌘A` "Select all" — parser accepts `ctrl+a, meta+a`
  (record_index.rs:3701) so `Ctrl+A` works but the modal does not show it. Filed
  as `KS-1e`.
- Reference registers `Shift+F` inside the dialog rows (Lte group) — no matching
  handler in the reference bundle's `keys:` extraction. Either the row displays
  a combo the app has not yet wired, or my enumeration missed a keys pattern in
  one of the 966 chunks. Filed as `KS-1f` with the raw `Lte` array quoted so a
  follow-up can prove or refute it against a browser capture.

## Reproduce

```bash
mkdir -p /tmp/cc-hk && cd /tmp/cc-hk
curl -s http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/ -o ref-shell.html
grep -oE '/assets/[^"]+\.js' ref-shell.html | sort -u > bundles.txt
mkdir -p chunks
cat bundles.txt | xargs -I{} -P 12 curl -s -o "chunks/{}" \
  "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001{}"
python3 enum-ref-hotkeys.py   # writes /tmp/cc-hk/ref-hotkey-registry.json
```
