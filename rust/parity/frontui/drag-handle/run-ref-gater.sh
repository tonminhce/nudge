#!/bin/sh
# Names the one node CC-11 says the port lacks, read from the live reference: its tag, full class string,
# every attribute, and its child. The two-sided probe proved both sides already carry 3
# `record-table-column-drag-and-drop` nodes and 8 draggable grips, so the gater is the only structural gap;
# this capture is what a port-side implementation has to match. Read-only page visit, quote-simple selector
# (the harness splices this expression into its own JS string, so an escaped inner quote breaks it).
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT="$REPO/rust/parity/frontui/drag-handle"
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")
CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/objects/people" \
CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 \
CAPTURE_ROOT_EXPR='document.querySelector(".record-index-container-gater-for-drag-select")' \
CAPTURE_OUT="$OUT/ref-gater.json" \
  node "$REPO/rust/tools/capture-show-page.mjs" > "$OUT/ref-gater.log" 2>&1 || echo "probe_rc=$?"
python3 - "$OUT/ref-gater.json" <<'PY'
import json
import re
import sys

d = json.load(open(sys.argv[1], encoding="utf-8"))
html = d.get("html") or ""
if not html:
    print("GATER_ABSENT found=", d.get("found"), "— read ref-gater.log")
    raise SystemExit(0)
print("outerHTML_len", len(html))
print("element:", html[:400])
print("attrs:", re.findall(r'([\w-]+)="([^"]*)"', html[: html.index(">") + 1]))
print("children_tags:", re.findall(r"<([a-z0-9]+)", html[html.index(">") + 1:])[:8])
print("child_class:", re.findall(r'class="([^"]*)"', html)[1:4])
PY
