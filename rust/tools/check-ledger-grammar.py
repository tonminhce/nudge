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
(`outside_rows`, `outside_bad_state`) and never fails a batch on them, because their owners are other lanes.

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
# MCP/AI tier) are the families added the same way. `AI` precedes `A` so the one-letter API prefix cannot
# shadow it.
ID = re.compile(r"^(?:FU|CC|UI|MO|PR|KS|FO|DB|AI|AB|A|WF)-[0-9]+[a-z]?$")
STATE = re.compile(r"^(?:OPEN|CLOSED|CEILING|OPEN-[A-Z]+)$")
DEFAULTS = (
    "rust/parity/coverage-census-2026-12-05/ledger-rows.md",
    "rust/UI_PARITY.md",
)
# A region is a pair of whole-line markers. `fold.sh` requires exactly one pair per generated block, so a second
# BEGIN line is itself a violation: the splice would take the first and leave the rest as dead text.
BEGIN = re.compile(r"^<!-- BEGIN (?:GENERATED ([a-z0-9-]+)|census-([a-z0-9-]+)-rows) -->$")
END = re.compile(r"^<!-- END (?:GENERATED ([a-z0-9-]+)|census-([a-z0-9-]+)-rows) -->$")


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def regions(lines):
    """Yield (name, kind, start, stop) per marker-delimited block, with the body given as index bounds.

    Bounds rather than slices because the caller also needs to know which lines are OUTSIDE every region: two
    blocks can hold identical row text, so the identity has to be positional.
    """
    found = []
    open_name = None
    open_at = 0
    for i, line in enumerate(lines):
        m = BEGIN.match(line)
        if m:
            if open_name:
                found.append((open_name, "unterminated", open_at, i))
            open_name = m.group(1) or m.group(2)
            open_at = i + 1
            continue
        e = END.match(line)
        if e:
            found.append(((e.group(1) or e.group(2)), "region", open_at, i))
            open_name = None
    if open_name:
        found.append((open_name, "unterminated", open_at, len(lines)))
    return found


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
    blocks = regions(lines)
    inside = {"rows": 0, "bad_state": 0, "bad_cells": 0, "ids": []}
    outside = {"rows": 0, "bad_state": 0}
    seen = {}
    for name, _, start, stop in blocks:
        body = []
        for j in range(start, stop):
            if not lines[j].startswith("|"):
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
    owned = set()
    for _, _, start, stop in blocks:
        owned.update(range(start, stop))
    for i, line in enumerate(lines):
        if i in owned or not line.startswith("|"):
            continue
        c = cells(line)
        if c and ID.match(c[0]):
            outside["rows"] += 1
            if not STATE.match(c[1] if len(c) > 1 else ""):
                outside["bad_state"] += 1
    dup = sorted(k for k, v in seen.items() if v > 1)
    print("LEDGER_GRAMMAR|file=%s|regions=%d|inside_rows=%d|bad_state=%d|bad_cells=%d|dups=%d[%s]"
          % (path, len(blocks), inside["rows"], inside["bad_state"], inside["bad_cells"],
             len(dup), " ".join(dup[:6])))
    print("LEDGER_GRAMMAR_DETAIL|file=%s|%s" % (path, " ".join(inside["ids"][:24]) or "clean"))
    print("LEDGER_GRAMMAR_OUTSIDE|file=%s|rows=%d|bad_state=%d"
          % (path, outside["rows"], outside["bad_state"]))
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
