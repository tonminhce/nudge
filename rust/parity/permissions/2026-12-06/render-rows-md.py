#!/usr/bin/env python3
"""Render `pr-rows.json` into the six-column ledger grammar the coverage-census region actually uses.

Measured on this branch: the PR rows published under `<!-- BEGIN GENERATED coverage-census-rows -->` sit in a
sub-table headed `| id | state | divergence | reference | port | anchor |` (rust/UI_PARITY.md:10545, 7 pipes),
not the canonical seven-column header at :9958. A row emitted with a `rows` cell therefore disagrees with its
own region width and `check-ledger-grammar.py` reports it as a bad cell, which is how a tier can look clean
while its tally silently drops rows. So this renderer writes six cells and refuses a seventh.

A literal pipe inside a cell would widen the row the same way, and these files are grepped rather than parsed,
so escaping is not an option: the cell text is reported and the pipe replaced with a bullet, and the count is
printed so the reader knows the note was re-worded by the instrument.

    python3 render-rows-md.py /tmp/pr-rows.json rust/parity/permissions/ledger-rows.md
"""
import json
import re
import sys
from pathlib import Path

HEADER = "| id | state | divergence | reference | port | anchor |"
SEP = "| --- | --- | --- | --- | --- | --- |"
# OPEN/CLOSED/CEILING/OPEN-WORDING/OPEN-PLANE are what the checker's STATE regex accepts.
STATE = re.compile(r"^(?:OPEN|CLOSED|CEILING|OPEN-[A-Z]+)$")


def cell(text, counters, rid, field, stream):
    text = " ".join(str(text).split())
    if "|" in text:
        counters["pipes"] += 1
        print("PIPE_ROW=%s field=%s - the note carried a literal pipe, replaced with a middle dot" % (
            rid, field), file=stream)
        text = text.replace("|", "·")
    return text


def main(argv):
    src, dst = Path(argv[1]), Path(argv[2])
    doc = json.load(open(src, encoding="utf8"))
    rows = doc["rows"] if isinstance(doc, dict) and "rows" in doc else doc
    sources = (doc.get("sources") or []) if isinstance(doc, dict) else []
    counters = {"pipes": 0, "bad_state": 0}
    out = [HEADER, SEP]
    order = sorted(rows, key=lambda r: int(re.sub(r"\D", "", str(r.get("id") or 0)) or 0))
    for r in order:
        rid, state = str(r.get("id", "")), str(r.get("state", "")).upper()
        if not re.match(r"^PR-\d+[a-z]?$", rid):
            print("SKIP key=%s (no published id)" % r.get("key"), file=sys.stderr)
            continue
        if not STATE.match(state):
            counters["bad_state"] += 1
            print("BAD_STATE %s state=%r - the tally would drop this row silently" % (rid, state),
                  file=sys.stderr)
        out.append("| %s | %s | %s | %s | %s | %s |" % (
            rid, state,
            cell(r.get("note"), counters, rid, "note", sys.stderr),
            cell(r.get("reference", "—"), counters, rid, "reference", sys.stderr),
            cell(r.get("port", "—"), counters, rid, "port", sys.stderr),
            cell(r.get("anchor", "—"), counters, rid, "anchor", sys.stderr)))
    # The region markers are what make this file fold-ready: `batch/fold.sh` splices a whole lane file between a
    # `census-<slug>-rows` pair, and `check-ledger-grammar.py` only machine-checks rows that sit inside one. Rows
    # outside every pair count as narrative, so a prose state cell there never reaches the published tally.
    tally = {}
    for r in order:
        tally[str(r.get("state", "")).upper()] = tally.get(str(r.get("state", "")).upper(), 0) + 1
    head = [
        "# Permission block rows (`PR-*`)",
        "",
        "Scored by `rust/parity/permissions/emit-permission-rows.py` from the four-sided window under",
        "`rust/parity/permissions/2026-12-06/`, sources: %s." % (", ".join(sources) or "no tracked source listed"),
        "Every reference frame and every port frame in that window were",
        "taken in the same run under a freshly minted token, and each leg is judged against the reference frame",
        "captured off the SAME plane - the rows that previously compared a reference `/metadata` answer with a port",
        "`/graphql` answer are re-derived here and their anchors moved off",
        "`rust/parity/metadata-op-extra-2026-12-04/`.",
        "",
        "This region supersedes the `census-pr-rows` block in",
        "`rust/parity/coverage-census-2026-12-05/ledger-rows.md`, which is generated from the stale 12-04 legs by",
        "`rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py`. One id must live in one",
        "region, so a fold that splices both publishes every `PR-*` twice and the tally counts them in both",
        "directions.",
        "",
    ]
    body = ["<!-- BEGIN census-pr-rows -->"] + out + ["<!-- END census-pr-rows -->"]
    dst.write_text("\n".join(head) + "\n" + "\n".join(body) + "\n", encoding="utf8")
    widths = {len(line.split("|")) for line in out[2:]}
    print("ROWS=%d PIPE_FIXUPS=%d BAD_STATE=%d WIDTHS=%s" % (
        len(out) - 2, counters["pipes"], counters["bad_state"], sorted(widths)))
    print("TALLY %s" % " ".join("%s=%d" % kv for kv in sorted(tally.items())))
    print("WROTE=%s" % dst)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
