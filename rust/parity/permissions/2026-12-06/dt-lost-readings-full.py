#!/usr/bin/env python3
"""Enumerate the audit's LOST READINGS without its 12-line display cap.

Read-only: same predicates as rust/tools/objective-audit.py (newest published batch measure log by
batch_key, `<FAM>_CEILINGED <id>:` marker), but every id is printed. The coordinator's tool truncates
its listing, so a count read off that listing is wrong - this prints the real set.

    python3 rust/parity/permissions/2026-12-06/dt-lost-readings-full.py [ref]   # default HEAD
"""

import collections
import os
import re
import subprocess
import sys

REF = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", "..", ".."))
LEDGER = "rust/UI_PARITY.md"


def sh(*args):
    return subprocess.run(args, capture_output=True, text=True, cwd=REPO).stdout


def batch_key(path):
    m = re.search(r"batch-([a-z]+)(\d+)", path)
    return (m.group(1), int(m.group(2))) if m else ("", 0)


logs = [p for p in sh("git", "ls-files", "rust/parity").splitlines()
        if p.endswith(".log") and "/batch-" in p and "measure" in p]
logs.sort(key=batch_key)
if not logs:
    print("NO_MEASURE_LOGS=1")
    sys.exit(0)
log = logs[-1]
body = sh("git", "show", "%s:%s" % (REF, log))
lost = [(m.group(1), m.group(2))
        for m in (re.match(r"^([A-Z]{2,4})_CEILINGED ([A-Z]{1,4}-\d+[a-z]?):", line)
                  for line in body.splitlines()) if m]
by_family = collections.Counter(f for f, _ in lost)
print("REF=%s AUDIT_LOG=%s" % (REF, log))
print("LOST_TOTAL=%d" % len(lost))
print("LOST_BY_FAMILY=%s" % dict(sorted(by_family.items())))

text = sh("git", "show", "%s:%s" % (REF, LEDGER))
states = {}
for _name, block in re.findall(
        r"<!-- BEGIN GENERATED ([a-z0-9-]+) -->(.*?)<!-- END GENERATED \1 -->", text, re.S):
    for line in block.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")] if line.strip().startswith("|") else []
        if len(cells) >= 2 and re.match(r"^[A-Z]{1,4}-\d+[a-z]?$", cells[0]):
            states[cells[0]] = cells[1]
for fam, rid in lost:
    if fam != "PR":
        continue
    print("PRLOST %s state=%s" % (rid, states.get(rid, "?")))
sys.exit(0)
