#!/usr/bin/env bash
# Read-only ledger audit: how much of each generated block actually carries state.
# A block with 1400 narrative lines and 0 OPEN markers cannot fail a batch, so the open-row tally
# taken from it is misleading. This prints the density per block; it changes nothing.
set -euo pipefail
cd "$(dirname "$0")/../.."
python3 - <<'PY'
import re, sys, os

path = os.environ.get("LEDGER", "rust/UI_PARITY.md")
s = open(path, encoding="utf8").read()
blocks = re.findall(
    r"<!-- BEGIN GENERATED ([a-z0-9-]+) -->(.*?)<!-- END GENERATED \1 -->", s, re.S
)
if not blocks:
    print("LEDGER=%s NO_GENERATED_BLOCKS" % path)
    raise SystemExit(1)

print("LEDGER=%s HEAD=%s" % (path, os.popen("git rev-parse --short HEAD").read().strip()))
scored = 0
for name, body in blocks:
    lines = len(body.splitlines())
    op = len(re.findall(r"\bOPEN\b", body))
    cl = len(re.findall(r"\bCLOSED\b", body))
    ids = len(set(re.findall(r"^\s*(?:#{2,4}\s*)?\|\s*((?:CC|CO|DT|KS|MO|UI)-\d+[a-z]?)\s*\|", body, re.M)))
    heads = len(re.findall(r"^#{2,4}\s+", body, re.M))
    state_bearing = op + cl
    scored += state_bearing
    flag = "" if state_bearing else "  <-- NARRATIVE ONLY: a regression here cannot fail a gate"
    print("%-22s lines=%5d OPEN=%3d CLOSED=%3d ids=%3d headings=%3d%s"
          % (name, lines, op, cl, ids, heads, flag))
print("TOTAL_STATE_MARKERS=%d" % scored)
PY
