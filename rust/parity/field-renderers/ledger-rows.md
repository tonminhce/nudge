# Field-renderer parity — measured ledger rows

Lane: `feature/field-renderers` (measurement census; this lane edits no `.rs`/`.css`).

The enumeration and the port renderer inventory live in
[`INVENTORY.md`](INVENTORY.md) — 25 declared field types, 22 instantiated in the reference, and which
types the port renders. This file only carries rows with two-sided measured numbers.

Instruments:
- [`rust/tools/field-renderer-parity.mjs`](../../tools/field-renderer-parity.mjs) — two-sided browser capture
  (cell render, inline editor, record detail) writing `grid.json`, `edit/cells.json`, `panel.json`, PNGs.
- [`rust/tools/field-renderer-parity-refmeta.py`](../../tools/field-renderer-parity-refmeta.py) — reference
  `/metadata` enum + per-object field list, one root per request, payload-verified.
- [`rust/tools/field-renderer-parity-typemap.py`](../../tools/field-renderer-parity-typemap.py) — type → object map.
- [`rust/tools/field-renderer-parity-digest.py`](../../tools/field-renderer-parity-digest.py) — artifact reader used
  to quote the numbers below.

Row format: `### FR-n | OPEN|CLOSED|CEILING`, then `divergence:` (port `file:line`), `anchor:` (the measured
numbers on both sides with their timestamps), `owner:`.

## Status

Phase 1 (measure-only, no build) is complete: enum, per-object type reachability, reference row census,
and the source-level renderer table. Phase 2 (two-sided DOM capture per type) waits for a free RAM window;
the captures were stopped mid-run on 2026-12-05T18:38Z because the machine was swapping, so no two-sided
cell/editor numbers are recorded yet and no row below is asserted.

<!-- rows appended by phase 2 -->
