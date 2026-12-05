#!/bin/sh
# Reference-side probe for CC-11. The census row claims the port has an extra drag handle inside every data
# row, with the reference carrying one `react-dnd-handle` per row header. Its own artifact cannot settle that:
# `motion-2026-12-05-tooltip/*-rows.json` truncates the class attribute at 40 characters, so the only
# drag-bearing name visible is "react-dnd-han…". CC-11's fix would remove a handle that gates row dragging
# (`record_index.rs:1226` returns early when the pointerdown target is inside `.cell-drag`), so the real names
# and their counts have to be read from the live reference first. Read-only page visits; no credential value
# is printed.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
OUT="$REPO/rust/parity/frontui/drag-handle"
mkdir -p "$OUT"
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")
# One capture per root: the whole row, a header cell, and the row container that actually exists upstream.
# outerHTML is capped by the harness at 60000 characters, which is why the row is captured on its own instead
# of taking the whole table. The selectors stay quote-simple on purpose — the harness splices this expression
# into its own double-quoted JS string, and an escaped inner quote reaches the page as a literal backslash and
# dies with "missing ) after argument list" (measured on the first run of this file).
#
# `row` is kept even though it is absent upstream: its absence is the measurement that says the port's
# `.record-table-row` class has no reference counterpart, so `rowparent` is the root that can answer CC-11.
for target in row header rowparent; do
  case "$target" in
    row) expr='document.querySelector(".record-table-row")';;
    header) expr='document.querySelector(".header-cell")';;
    rowparent) expr='document.querySelector(".table-cell-0-0").parentElement';;
  esac
  CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/objects/people" \
  CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 CAPTURE_ROOT_EXPR="$expr" \
  CAPTURE_OUT="$OUT/ref-$target.json" \
    node "$REPO/rust/tools/capture-show-page.mjs" > "$OUT/ref-$target.log" 2>&1 || echo "probe_rc=$? target=$target"
done
python3 - "$OUT" <<'PY'
import collections
import glob
import json
import os
import re
import sys

base = sys.argv[1]
for path in sorted(glob.glob(base + "/ref-*.json")):
    d = json.load(open(path, encoding="utf-8"))
    html = d.get("html") or ""
    name = os.path.basename(path)
    if not html:
        print(f"{name:16} root NOT FOUND — see {name.replace('.json', '.log')}")
        continue
    classes = collections.Counter()
    for attr in re.findall(r'class="([^"]*)"', html):
        for token in attr.split():
            classes[token] += 1
    drag = {k: v for k, v in sorted(classes.items()) if "drag" in k.lower() or "handle" in k.lower()}
    testids = collections.Counter(re.findall(r'data-testid="([^"]+)"', html))
    print(f"{name:16} len={len(html):6} tags={len(re.findall(r'<[a-z]', html)):4} "
          f"drag_or_handle={drag} testids={dict(list(testids.items())[:8])}")
    print(f"{'':16} all_classes={dict(list(classes.items())[:24])}")
PY
