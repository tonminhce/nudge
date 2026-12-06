#!/bin/sh
# Re-capture every artifact the PR emitter scores, both sides, in one run, under a freshly minted token.
#
# Why this exists: the tracked legs under rust/parity/metadata-op-extra-2026-12-04/ were captured at
# 04:41Z/04:43Z on 2026-12-06, and 9b53137e ("Route the recordPermissions root past the stub and prove its
# two refusal frames") landed at 18:15 local. So the published PR rows score a port that no longer exists.
# This script writes the same filenames in the same line shapes into this directory so the emitter can be
# pointed at current code.
#
# The reference is queried through /metadata and /graphql with queries only and random unresolvable ids, so
# nothing is written to it. Refuses to run on a dead reference token: an expired token returns a well-formed
# frame over an empty read, and that is the false green this block must not ship.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../../.." && pwd)
CAPS="$WORKTREE/rust/parity/metadata-op-extra-2026-12-04"
OUT=$(cd "$(dirname "$0")" && pwd)
LANE_PORT=${LANE_PORT:-3074}

LANE_REF_TOKEN=${LANE_REF_TOKEN:-/tmp/pr-lane/ref-token.json}
LANE_PORT_TOKEN=${LANE_PORT_TOKEN:-/tmp/pr-lane/port-token.json}
export NUDGE_REF_ORIGIN=${NUDGE_REF_ORIGIN:-http://127.0.0.1:3001}
export NUDGE_PORT_ORIGIN="http://127.0.0.1:$LANE_PORT"
export NUDGE_REF_TOKEN_FILE="$LANE_REF_TOKEN"
export NUDGE_PORT_TOKEN_FILE="$LANE_PORT_TOKEN"
export MC_PORT_ORIGIN="$NUDGE_PORT_ORIGIN"
export MC_REF_TOKEN_FILE="$LANE_REF_TOKEN"
export MC_PORT_TOKEN_FILE="$LANE_PORT_TOKEN"

stamp() {
  printf '# re-capture %s by rust/parity/permissions/2026-12-06/capture-all.sh: minted ref token, lane port on %s against nudge_ui_parity, queries only, random unresolvable ids, the read-only reference was not written\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$LANE_PORT"
}

probe() {
  python3 - "$NUDGE_REF_ORIGIN" "$LANE_REF_TOKEN" <<'PY'
import json, sys, urllib.request, urllib.parse
origin, key = sys.argv[1], sys.argv[2]
token = json.load(open(key))
head = {"Content-Type": "application/json", "Origin": origin,
        "Authorization": "Bearer " + token["token"]}
if token.get("origin"):
    head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
body = json.dumps({"query": 'query{ objects(paging: {first: 200}){ edges{ node{ id namePlural } } } }'}).encode()
req = urllib.request.Request(origin + "/metadata", data=body, headers=head, method="POST")
doc = json.loads(urllib.request.urlopen(req, timeout=60).read().decode("utf8", "replace"))
rows = ((((doc.get("data") or {}).get("objects") or {}).get("edges")) or [])
print("REF_PROBE_OBJECTS=%d" % len(rows))
sys.exit(0 if rows else 1)
PY
}

if ! probe > "$OUT/probe.txt" 2>&1; then
  # A cached token is ~30 minutes old at best and a dead one answers a well-formed frame over an empty read.
  # So mint a fresh one and re-probe before refusing: the run is still two-sided because both halves follow
  # this mint, and the refusal below only stands when even a fresh mint cannot get countable rows back.
  cat "$OUT/probe.txt"
  echo "REF_TOKEN_STALE=1 - minting a fresh token and re-probing"
  python3 "$WORKTREE/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$LANE_REF_TOKEN" \
    > "$OUT/mint.txt" 2>&1
  echo "MINT_RC=$? bytes=$(wc -c < "$OUT/mint.txt" | tr -d ' ')"
  if ! probe > "$OUT/probe.txt" 2>&1; then
    cat "$OUT/probe.txt"
    echo "REF_TOKEN_DEAD=1 - refusing to write captures over an empty read"
    exit 4
  fi
fi
cat "$OUT/probe.txt"
echo "REF_TOKEN_LIVE=1"

cd "$CAPS"
stamp > "$OUT/legs-record-permissions-contract.txt"
python3 capture-record-permissions-contract.py >> "$OUT/legs-record-permissions-contract.txt" 2>&1
echo "CONTRACT_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-contract.txt")"

stamp > "$OUT/legs-core-validation-breadth.txt"
python3 capture-core-validation-breadth.py >> "$OUT/legs-core-validation-breadth.txt" 2>&1
echo "CORE_BREADTH_RC=$? lines=$(wc -l < "$OUT/legs-core-validation-breadth.txt")"

stamp > "$OUT/legs-record-permissions-nesting.txt"
python3 capture-record-permissions-nesting.py >> "$OUT/legs-record-permissions-nesting.txt" 2>&1
echo "NESTING_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-nesting.txt")"

stamp > "$OUT/legs-record-permissions-dto.txt"
python3 capture-record-permissions-dto.py >> "$OUT/legs-record-permissions-dto.txt" 2>&1
echo "DTO_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-dto.txt")"

stamp > "$OUT/legs-record-permissions-typerefs.txt"
SECTION=shape python3 capture-record-permissions-shape.py >> "$OUT/legs-record-permissions-typerefs.txt" 2>&1
echo "TYPEREFS_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-typerefs.txt")"

stamp > "$OUT/legs-record-permissions-leaf-selection.txt"
SECTION=leaf python3 capture-record-permissions-shape.py >> "$OUT/legs-record-permissions-leaf-selection.txt" 2>&1
echo "LEAF_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-leaf-selection.txt")"

PORTSH="$WORKTREE/rust/parity/coverage-census-2026-12-05/permissions/capture-port-permission-shapes.py"
PORTDIR="$WORKTREE/rust/parity/coverage-census-2026-12-05/permissions"

# The emitter pairs a shape artifact with a sibling named <stem>-port.txt (emit-permission-rows.py:470), so the
# port half must land in that exact name, not appended to the reference file. Six PR rows sit CEILING only
# because the dated dir has the reference halves alone.
stamp > "$OUT/legs-record-permissions-dto-port.txt"
( cd "$PORTDIR" && SECTION=dto python3 "$PORTSH" ) >> "$OUT/legs-record-permissions-dto-port.txt" 2>&1
echo "DTO_PORT_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-dto-port.txt")"

stamp > "$OUT/legs-record-permissions-typerefs-port.txt"
( cd "$PORTDIR" && SECTION=shape python3 "$PORTSH" ) >> "$OUT/legs-record-permissions-typerefs-port.txt" 2>&1
echo "TYPEREFS_PORT_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-typerefs-port.txt")"
( cd "$PORTDIR" && SECTION=planeprobe python3 "$PORTSH" ) >> "$OUT/legs-record-permissions-typerefs-port.txt" 2>&1
echo "PLANEPROBE_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-typerefs-port.txt")"

# The leaf legs pair by leg name inside ONE file, so the port half is appended rather than siblingled.
( cd "$PORTDIR" && SECTION=leaf python3 "$PORTSH" ) >> "$OUT/legs-record-permissions-leaf-selection.txt" 2>&1
echo "LEAF_PORT_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-leaf-selection.txt")"

stamp > "$OUT/legs-record-permissions-raw.txt"
python3 "$WORKTREE/rust/parity/permissions/2026-12-06/capture-record-permissions-raw.py" \
  >> "$OUT/legs-record-permissions-raw.txt" 2>&1
echo "RAW_RC=$? lines=$(wc -l < "$OUT/legs-record-permissions-raw.txt")"

echo "CAPTURE_DONE $(date -u +%Y-%m-%dT%H:%M:%SZ)"
