#!/usr/bin/env bash
# Capture the core-plane variable-type universe on BOTH sides into one tracked artifact.
#
# The permission block's central fix is a closed list of type names, and a closed list is only evidence when
# something re-measures it after every change: the pins assert the port's own behaviour, and the reference
# halves of these legs came from a token that expires in half an hour. So this runs inside the capture window,
# under the same freshly minted token as every other leg, and writes `legs-universe.txt` next to them.
#
# Read-only on the reference: every document posts `definitelyNotARoot`, a root neither plane serves, so
# validation fails before resolution and no row can be written however the reference answers.
#
#   LANE_PORT=3112 sh rust/parity/permissions/2026-12-06/capture-universe-legs.sh
set -u

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
OUT=${UNIVERSE_LEGS:-$DIR/legs-universe.txt}
LANE_PORT=${LANE_PORT:-3112}

{
  printf '# universe legs %s by capture-universe-legs.sh: every name the reference core path declares was posted\n' \
    "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf '# as query Q($x: <T>) { definitelyNotARoot { id } } on both planes and both sides, port on %s against\n' \
    "$LANE_PORT"
  printf '# nudge_ui_parity and the read-only reference under one freshly minted token; nothing was written.\n'
} > "$OUT"

LANE_PORT="$LANE_PORT" python3 "$DIR/probe-universe-both-sides.py" >> "$OUT" 2>&1
rc=$?
printf 'UNIVERSE_CAPTURE_RC=%s lines=%s agree=%s diverge=%s\n' "$rc" \
  "$(grep -c '^LEG ' "$OUT")" "$(grep -c ' -> AGREE$' "$OUT")" "$(grep -c ' -> DIVERGE$' "$OUT")"

[ "$rc" -eq 0 ] && [ "$(grep -c ' -> AGREE$' "$OUT")" -gt 0 ]
