# Handoff for the census lane's CC rows (front-ui lane, 2026-12-06)

This file is deliberately NOT in `rust/tools/batch/fold.sh`'s splice list — the lane writes spliced rows in
`2026-12-05-ledger-rows.md` (its own `FU-*` rows) and `ui-parity-diff.md`. Everything below is text the
OWNERS of these ids have to place, so it is recorded here rather than sent only in chat.

## Measured: the published `front-ui` spans are old copies of this lane's files

`origin/main` = `87518394`. Neither `097d7ecf` nor `fbd57dba` is an ancestor of it
(`git merge-base --is-ancestor` returns no for both), so the two spans were spliced from earlier tips:

| span | published lines | byte-identical to | that commit's stamp |
|---|---|---|---|
| `front-ui-rows` | 620 | `54df27d6` | 2026-12-06 08:59:28 +0700 — before the state-token rewrite `7b293fd4` (17:49) |
| `ui-parity-diff` | 1859 | `f7828aba` | 2026-12-06 03:53:08 +0700 — before the CC-id extraction `58cb3292` (18:08) |

Both fixes are pushed; they just have not been folded. Splicing the lane's current tip into a temp copy of
the published ledger (read-only simulation, `/tmp/fui-ledger-respliced.md`) measures:

```
BEFORE scored_rows=286 open_rows=145  families {CC 59 …}  dups [CC-11 CC-12 CC-13 CC-4 CC-5 CC-6 CC-7 CC-8 CC-9]
       grammar: inside_rows=359 bad_state=26 bad_cells=3
AFTER  scored_rows=262 open_rows=145  families {CC 35 …}  dups []
       grammar: inside_rows=345 bad_state=0 bad_cells=0
```

So the 26 prose state cells the audit reports are all inside these two stale spans, all 24 counted `CC-*`
rows they carry are the census lane's ids duplicated, and removing them changes `open_rows` by **zero** —
they never counted as open either. The scored total falls 286 → 262 because those 24 rows were double-counted
noise, not because coverage was lost.

## The `FU` family is not in the tally's id set

`rust/tools/ledger-open-rows.py:18` is
`^((?:CC|CO|DT|KS|MO|PR|FO|UI|WF)-[0-9]+[a-z]?)\b` — no `FU`. Applying that test to this lane's two files as
they now stand:

```
ui-parity-diff.md            tool_countable_rows=0  fu_rows_invisible=0
2026-12-05-ledger-rows.md    tool_countable_rows=0  fu_rows_invisible=31  bare_state=31  prose_state=0
```

The lane's 31 rows (15 `OPEN`, 14 `CLOSED`, 2 `CEILING`, measured with `rust/parity/frontui/block-state-tally.py`)
therefore contribute **nothing** to the audit number: after the fold, this tier is not scored at all. The
narrow fix is the coordinator's one line — add `FU` to the alternation. The lane does not re-key its rows
into `CC`/`UI`/`FO` because those ids belong to other regions and the `FU-n` names are cited from
`ui-parity-diff.md` and three lane docs.

## Paste-ready counted result for the census lane's `CC-13` row

`CC-13` is scored in `coverage-census-rows` (`rust/UI_PARITY.md:9156`, state `OPEN-DOM`) with the numbers from
the pre-extension instrument: port `focusables 71` / `reachable 32`, gate tally
`{"div[role=menu][hidden][inert]": 32, "css-invisible": 2}`. That tally only walked nodes carrying an explicit
tabindex, so it accounted for 34 of the port's 39 blocked nodes. The extended walk
(`rust/parity/frontui/drag-handle/probe-drag-and-focus.mjs:157`) classifies **every** focusable by the gate that
blocks it; the pair `rust/parity/frontui/drag-handle/dragfocus10-{port,reference}.json` (11:03Z, bundle
`nudge-front-app-c579f3ff348dd1d8`) fully attributes it. Verdict unchanged: `OPEN`, direction inverted from the
original census wording.

```
| CC-13 | OPEN-DOM | **Port has FEWER reachable tab stops, and its blocked nodes are dead menu DOM, not extra
tab stops.** Counted with the gate walk over every focusable, pair `dragfocus10`: port 74 focusables / **35
reachable** / 39 blocked = **32 behind an ancestor `div[role=menu][hidden][inert]`** + 7 `css-invisible`;
reference 52 / **51 reachable** / 1 blocked = **0 behind `[hidden]`/`[inert]`** + 1 `css-invisible`. The 30
`tabindex=-1` nodes are 0-reachable, so the eagerly-mounted menu changes no tab order | … | … |
```

Two things the row must not lose when it is rewritten: the table legs are fixture-dependent, so the port's
`table-body` leg moved `−8 → −5` and the total `−20 → −16` when its parity fixture went from 1 rendered row to
2 (`cells 39 → 75`, `rowGrips 2 → 4`) with no code change; and the reference's `/settings/profile` leg (same
pair, 1357 focusables / 1356 reachable / 1 blocked, again 0 behind `[hidden]`/`[inert]`) is counted in this
lane's `FU-11`, not there.

## `CC-11`'s class-hook leg now reads 4 vs 3 on the port's 2-row fixture

The row at `:9154` states `columnDragDropClass 3 == 3` and `cell-drag 3 / 0`, measured on the 1-row pair. On
`dragfocus10` the port reports `cellDrag 4` and `columnDragDropClass 4` against the reference's `3`, and
`gripRoledescription` 9 vs 8, while `anyHeaderCell 12 == 12` and `[data-dnd-sortable-handle] 7 == 7` still hold.
Nothing here says the census number was wrong when taken — it says the leg is row-count dependent and should
name the rendered row count when it is next quoted. The owner of `CC-11` decides; this lane writes no row in
their region.
