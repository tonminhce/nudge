# KS-1 hotkey tier — raw captures (2026-12-06)

## Bundle enumeration (read-only GET against twenty-ref :3001, no writes)
- `ref-hotkey-registry-2026-12-06.json` — 31 unique combos across 99 registration
  sites in 966 chunks (12 MB). Keys: `bundle`, `chunksScanned`, `registrationSites`,
  `uniqueCombos[]`, `combosByChunk{}`. Every combo listed with the chunk(s) that
  registered it.
- `enum-ref-hotkeys.py` — the extraction script (125 lines). Scans `keys:[…]`
  patterns, expands ts-key-enum references and template literals, normalises
  modifier case.

## Narrative
- `README.md` — method writeup + reference dialog array tables (Lte/kte/Mte, 9
  rows / 3 groups) + port source inventory (4 mechanisms: help modal, parser call
  sites, raw keydown handler, aria-keyshortcuts) + cross-check table + caveats.

## No token bodies, no credentials captured
The bundle fetch is un-authenticated GET on `/assets/*.js` (public static
resources). The reference token was NOT read for this pass.
