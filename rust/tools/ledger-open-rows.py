#!/usr/bin/env python3
"""List the ledger's open rows, per family and per region.

The completion audit needs a per-row list, not a tally: `check-ledger-grammar.py` reports how many
rows are mis-shaped, this reports WHICH rows are still open so a batch can be judged on the rows
rather than on a number. Read-only: it never writes.

Usage: python3 rust/tools/ledger-open-rows.py [path/to/UI_PARITY.md]
"""

import collections
import os
import re
import sys

LEDGER = sys.argv[1] if len(sys.argv) > 1 else "rust/UI_PARITY.md"
OPEN = ("OPEN", "CEILING")
ID = re.compile(r"^((?:CC|CO|DT|FU|KS|MO|PR|FO|FR|UI|WF)-[0-9]+[a-z]?)\b")

if not os.path.exists(LEDGER):
    raise SystemExit("ledger not found: %s" % LEDGER)

text = open(LEDGER, encoding="utf8").read()
regions = re.findall(
    r"<!-- BEGIN GENERATED ([a-z0-9-]+) -->(.*?)<!-- END GENERATED \1 -->", text, re.S)

by_family = collections.Counter()
open_rows = []
seen = collections.defaultdict(list)
for name, body in regions:
    for line in body.splitlines():
        row = line.strip()
        if not row.startswith("|"):
            continue
        cells = [c.strip().strip("`") for c in row.strip("|").split("|")]
        if len(cells) < 2:
            continue
        m = ID.match(cells[0])
        if not m:
            continue
        rid = m.group(1)
        state = cells[1].split()[0].upper() if cells[1] else ""
        seen[rid].append(name)
        by_family[rid.split("-")[0]] += 1
        if state.startswith(OPEN):
            open_rows.append((rid, state, name, cells[2][:70] if len(cells) > 2 else ""))

print("LEDGER=%s regions=%d scored_rows=%d open_rows=%d"
      % (LEDGER, len(regions), sum(by_family.values()), len(open_rows)))
print()
print("scored rows per family: %s" % dict(sorted(by_family.items())))
print()
for rid, state, region, note in sorted(open_rows):
    print("  %-9s %-10s %-24s %s" % (rid, state, region, note))
dups = {k: v for k, v in seen.items() if len(v) > 1}
if dups:
    print()
    print("ids appearing in more than one region: %s" % sorted(dups))
