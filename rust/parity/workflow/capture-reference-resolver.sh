#!/usr/bin/env bash
# Reference leg for the workflow step-input resolver parity.
#
# Reads the resolver modules OUT OF the running twenty-ref container (read-only:
# docker cp only takes bytes out, nothing is written to the reference or its
# database), proves they are the same bytes the repo has captured under
# rust/parity/workflow/ref-source/, then executes them in node against
# resolve-matrix.json. The reference has no read-only wire surface for per-step
# resolution, so this executed-bundle capture is the reference-side measurement.
#
# Usage: bash rust/parity/workflow/capture-reference-resolver.sh
set -uo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
HERE="$REPO_ROOT/rust/parity/workflow"
OUT_DIR="$HERE/resolver-parity-2026-12-05"
OUT="$OUT_DIR/reference-resolver.json"
SCRATCH="${WF_REF_ORACLE_SCRATCH:-/tmp/wf-ref-oracle}"
CONTAINER="${WF_REF_CONTAINER:-twenty-ref}"
DIST="/app/packages/twenty-shared/dist/utils"

command -v docker node >/dev/null 2>&1 || { echo "MISSING_DEPS=docker node"; exit 3; }

rm -rf "$SCRATCH"
mkdir -p "$SCRATCH/validation" "$SCRATCH/node_modules/@sniptt" "$OUT_DIR"

docker cp "$CONTAINER:$DIST/variable-resolver.mjs" "$SCRATCH/variable-resolver.mjs" || { echo "CP_FAIL=variable-resolver"; exit 4; }
docker cp "$CONTAINER:$DIST/evalFromContext.mjs" "$SCRATCH/evalFromContext.mjs" || { echo "CP_FAIL=evalFromContext"; exit 4; }
docker cp "$CONTAINER:$DIST/validation/isDefined.mjs" "$SCRATCH/validation/isDefined.mjs" || { echo "CP_FAIL=isDefined"; exit 4; }
docker cp "$CONTAINER:/app/node_modules/@sniptt/guards" "$SCRATCH/node_modules/@sniptt/guards" || { echo "CP_FAIL=guards"; exit 4; }

cp "$HERE/reference-resolver-oracle.mjs" "$SCRATCH/reference-resolver-oracle.mjs"

provenance() {
  local deployed="$1" committed="$2" label="$3"
  local a b
  a="$(md5 -q "$deployed" 2>/dev/null)"
  b="$(md5 -q "$committed" 2>/dev/null)"
  if [ -n "$a" ] && [ "$a" = "$b" ]; then
    echo "PROVENANCE_$label=identical_to_committed_capture"
  else
    echo "PROVENANCE_$label=DIFFERS deployed=$a committed=$b"
  fi
}

provenance "$SCRATCH/variable-resolver.mjs" "$HERE/ref-source/variable-resolver.ref.mjs" "VARIABLE_RESOLVER"
provenance "$SCRATCH/evalFromContext.mjs" "$HERE/ref-source/evalFromContext.ref.mjs" "EVAL_FROM_CONTEXT"

cp "$SCRATCH/validation/isDefined.mjs" "$HERE/ref-source/isDefined.ref.mjs"

node "$SCRATCH/reference-resolver-oracle.mjs" "$HERE/resolve-matrix.json" "$OUT"
echo "ORACLE_RC=$?"
echo "CAPTURED=$OUT"

python3 - "$OUT" <<'PY'
import json
import sys

report = json.load(open(sys.argv[1]))
states = {}
for row in report["cases"]:
    for leg in ("whole", "template", "isReference"):
        key = f'{leg}:{row[leg]["state"]}'
        states[key] = states.get(key, 0) + 1
for row in report["trees"]:
    key = f'tree:{row["whole"]["state"]}'
    states[key] = states.get(key, 0) + 1
print("REFERENCE_STATE_COUNTS=" + " ".join(f"{k}={v}" for k, v in sorted(states.items())))
print(f'CASES={len(report["cases"])} TREES={len(report["trees"])}')
threw = [r["id"] for r in report["cases"] if r["whole"]["state"] == "threw"]
print(f'REFERENCE_THREW_CASES={threw}')
PY
