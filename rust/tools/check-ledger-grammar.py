#!/usr/bin/env python3
"""Assert the ledger's row grammar where an instrument is the writer, and count the residue where it is not.

`rust/parity/coverage-census-2026-12-05/ledger-rows.md` holds the regions that
`measure-batch-ledger.sh` rewrites (`<!-- BEGIN census-<slug>-rows -->`), and `rust/UI_PARITY.md` holds the
spans that `batch/fold.sh` splices (`<!-- BEGIN GENERATED coverage-census-rows -->`, `coordinator-rows`, ...).
A row inside one of those regions is machine-owned or machine-spliced: its state cell must be exactly `OPEN`,
`CLOSED`, `CEILING` or `OPEN-<UPPER>`, and its column count must match the header of the table it sits in. A
prose state cell is not a style problem - the published tally keys on that cell, so `CLOSED by BM8` counts as
neither open nor closed and the ledger silently loses the row from every count while still printing it.

Rows outside those regions are hand-written tables in the narrative sections. This script counts them
(`outside_rows`, `outside_bad_state`, `outside_bad_cells`) and never fails a batch on them, because their owners
are other lanes. In a lane's own file the whole file is the fold's payload, so `outside_bad_cells` there is
exactly what the next splice will surface in `rust/UI_PARITY.md`.

Exit: 0 = every machine-owned row is well-formed, 1 = at least one violation inside a region, 2 = a path could
not be read. The stamp lines are `KEY=value` on one line each because the display path rewrites multi-line
structured output.

    python3 rust/tools/check-ledger-grammar.py                    # both tracked defaults
    python3 rust/tools/check-ledger-grammar.py <file> [...]      # explicit paths
"""

import json
import re
import sys

# `FO` is the fourth machine-written family (metadata field ORDER). Without it in this alternation the FO rows
# sit inside a `census-fo-rows` region that the checker skips and match no id pattern, so the region is invisible
# to BOTH counters - inside_rows and outside_rows - and a prose state cell there would never be reported.
# `DB` (the backend/schema plane), `UI` (the DOM captures), `WF` (the workflow engine tier) and `AI` (the
# MCP/AI tier) are the families added the same way. `DT` is the DTO type-shape family, whose rows are in the
# published ledger under `GENERATED dto-field-rows` - without the prefix here the whole family is invisible to
# BOTH counters, so its state cells and column counts are never checked even though the batch splices them.
# `AI` precedes `A` so the one-letter API prefix cannot shadow it.
ID = re.compile(r"^(?:FU|CC|UI|MO|PR|KS|FO|DB|AI|DT|AB|A|WF|FR)-[0-9]+[a-z]?$")
STATE = re.compile(r"^(?:OPEN|CLOSED|CEILING|OPEN-[A-Z]+)$")
DEFAULTS = (
    "rust/parity/coverage-census-2026-12-05/ledger-rows.md",
    "rust/UI_PARITY.md",
)
# A region is a pair of whole-line markers. `fold.sh` requires exactly one GENERATED pair per published block, so
# a second pair of the same name is reported as `dup_begin`. A `census-*-rows` pair nested inside a `GENERATED`
# span is legal input - the lane file keeps its own markers and the fold splices the file whole - and rows are
# attributed to the innermost block, so the nesting cannot fake duplicates.
BEGIN = re.compile(r"^<!-- BEGIN (?:GENERATED ([a-z0-9-]+)|census-([a-z0-9-]+)-rows) -->$")
END = re.compile(r"^<!-- END (?:GENERATED ([a-z0-9-]+)|census-([a-z0-9-]+)-rows) -->$")


def cells(line):
    # A markdown cell may contain a literal pipe only as `\|` - the emitters write grep patterns and route
    # alternations into the description cell, so splitting on a bare `|` invents columns the renderer never sees.
    s = line.strip().strip("|")
    return [c.strip() for c in re.split(r"(?<!\\)\|", s)]


def regions(lines):
    """Yield (name, kind, start, stop, depth) per marker-delimited block, plus stray-END and duplicate-BEGIN
    counts.

    Bounds rather than slices because the caller also needs to know which lines are OUTSIDE every region: two
    blocks can hold identical row text, so the identity has to be positional.

    A block nested inside another is legal input (a lane file carries its own `census-*-rows` pairs and the
    batch splices the whole file into a `GENERATED` span), so the markers are kept on a stack and each block
    records its depth. Attribution is then innermost-wins: without it a wrapped block's rows are counted twice
    and every id in the file looks duplicated. Measured on the simulated BM splice of `ledger-rows.md` into
    `GENERATED coverage-census-rows`: flat attribution read `dups=24`, innermost reads `dups=0`.
    """
    found = []
    stack = []
    stray_end = 0
    dup_begin = 0
    for i, line in enumerate(lines):
        m = BEGIN.match(line)
        if m:
            name = m.group(1) or m.group(2)
            if any(s[0] == name for s in stack):
                # A region opened twice under the same name: the splice takes the first pair and the rest of the
                # block becomes dead text, so the duplicate itself is reported even though rows are attributed.
                dup_begin += 1
            stack.append((name, i + 1, len(stack)))
            continue
        e = END.match(line)
        if e:
            name = e.group(1) or e.group(2)
            if not stack:
                # An END with nothing open cannot delimit a region. Treating it as one used to open the block at
                # line 0, which claimed the whole file and manufactured duplicates out of clean rows.
                stray_end += 1
                continue
            open_name, start, depth = stack.pop()
            found.append((open_name, "region" if open_name == name else "name-mismatch", start, i, depth))
    for open_name, start, depth in stack:
        found.append((open_name, "unterminated", start, len(lines), depth))
    return found, stray_end, dup_begin


def owner_of(i, blocks):
    """The innermost block containing line `i`, or None when the line is outside every region."""
    best = None
    for b in blocks:
        if b[2] <= i < b[3] and (best is None or b[2] > best[2]):
            best = b
    return best


def region_width(rows):
    """The column count the region's own rows agree on, and how the expectation was chosen.

    `header` when a `| --- |` separator is present, `mode` when the region holds only bare rows - the emitter
    writes `<!-- BEGIN census-pr-rows -->` followed straight by the table body, because `batch/fold.sh` supplies
    the header when it splices. Six hardcoded columns would be wrong for `coordinator-rows`, which is five.
    """
    widths = {}
    for _, w in rows:
        widths[w] = widths.get(w, 0) + 1
    mode = max(widths, key=lambda w: (widths[w], w))
    return mode, widths, "mode"


def is_separator(line):
    """A markdown `| --- | :--: |` row: it carries the column count of the header directly above it."""
    s = line.strip()
    return s.startswith("|") and "-" in s and set(s.replace("|", "").replace(" ", "")) <= {"-", ":"}


def scan(path):
    try:
        lines = open(path, encoding="utf8").read().splitlines()
    except OSError as exc:
        print("LEDGER_GRAMMAR|file=%s|unreadable=%s" % (path, type(exc).__name__))
        return None
    blocks, stray_end, dup_begin = regions(lines)
    inside = {"rows": 0, "bad_state": 0, "bad_cells": 0, "ids": []}
    outside = {"rows": 0, "bad_state": 0, "bad_cells": 0, "ids": []}
    seen = {}
    for block in blocks:
        name, _, start, stop, _depth = block
        body = []
        for j in range(start, stop):
            if owner_of(j, blocks) is not block or not lines[j].startswith("|"):
                continue
            c = cells(lines[j])
            if c and ID.match(c[0]):
                body.append((j, len(c)))
        mode, _widths, _how = region_width(body) if body else (None, {}, "empty")
        # The expectation is PER TABLE, which is what the docstring promises. Measured why it matters: a
        # region-wide "first separator wins" rule reads the five-column CC table at the top of
        # `ledger-rows.md` and then calls every six-column row the emitters write a width violation - 244
        # false positives waiting for the next fold - while also missing a genuinely ragged table whose
        # header appears mid-region.
        header = None
        want_of = {}
        for j in range(start, stop):
            if is_separator(lines[j]):
                header = len(cells(lines[j]))
                continue
            if j in {k for k, _ in body}:
                want_of[j] = (header, "table") if header is not None else (mode, "mode")
        for j, w in body:
            line_cells = cells(lines[j])
            rid = line_cells[0]
            want, how = want_of[j]
            inside["rows"] += 1
            seen[rid] = seen.get(rid, 0) + 1
            if not STATE.match(line_cells[1] if len(line_cells) > 1 else ""):
                inside["bad_state"] += 1
                inside["ids"].append("%s:%s" % (rid, (line_cells[1] if len(line_cells) > 1 else "<empty>")[:40]))
            if want and w != want:
                inside["bad_cells"] += 1
                inside["ids"].append("%s:width=%d(want %d via %s in %s)" % (rid, w, want, how, name))
    hdr = None
    for i, line in enumerate(lines):
        if owner_of(i, blocks) or not line.startswith("|"):
            hdr = None
            continue
        if is_separator(line):
            hdr = len(cells(line))
            continue
        c = cells(line)
        if not (c and ID.match(c[0])):
            continue
        outside["rows"] += 1
        if not STATE.match(c[1] if len(c) > 1 else ""):
            outside["bad_state"] += 1
            outside["ids"].append("%s:%s" % (c[0], (c[1] if len(c) > 1 else "<empty>")[:40]))
        # Width is checked outside the regions too, and state is still only counted. Measured why: the two rows
        # the batch fold turned into published violations (`CC-18a` at 7 cells, `CC-29` at 9, both against a
        # 5-column header) sat OUTSIDE every marker pair in the lane file, so the state-only outside pass let
        # them reach `rust/UI_PARITY.md` unseen. They are reported, not fatal - in the published file an
        # unregioned row belongs to a narrative section another lane owns.
        if hdr and len(c) != hdr:
            outside["bad_cells"] += 1
            outside["ids"].append("%s:width=%d(want %d via table outside regions)" % (c[0], len(c), hdr))
    dup = sorted(k for k, v in seen.items() if v > 1)
    print("LEDGER_GRAMMAR|file=%s|regions=%d|nested=%d|stray_end=%d|dup_begin=%d|inside_rows=%d|bad_state=%d"
          "|bad_cells=%d|dups=%d[%s]"
          % (path, len(blocks), sum(1 for b in blocks if b[4]), stray_end, dup_begin, inside["rows"],
             inside["bad_state"], inside["bad_cells"], len(dup), " ".join(dup[:6])))
    print("LEDGER_GRAMMAR_DETAIL|file=%s|%s"
          % (path, " ".join((inside["ids"] + outside["ids"])[:24]) or "clean"))
    print("LEDGER_GRAMMAR_OUTSIDE|file=%s|rows=%d|bad_state=%d|bad_cells=%d"
          % (path, outside["rows"], outside["bad_state"], outside["bad_cells"]))
    return inside["bad_state"] + inside["bad_cells"]


def main(argv):
    paths = argv[1:] or list(DEFAULTS)
    verdicts = []
    for p in paths:
        r = scan(p)
        if r is None:
            return 2
        verdicts.append(r)
    total = sum(verdicts)
    print("LEDGER_GRAMMAR_TOTAL|violations=%d|files=%d" % (total, len(paths)))
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
