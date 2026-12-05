#!/bin/sh
# Drive the size-wall legs against a live port server and a signed reference, into a tracked file.
#
# Requires: the lane binary built (cargo build -p nudge-server), a nudge-server listening on
# MC_PORT_ORIGIN booted from /tmp/nudge-server-ui-parity.env, and a fresh reference token at
# MC_REF_TOKEN_FILE (rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json <out>).
# Run from the cargo workspace root: rust/.
set -u
PDIR=parity/metadata-parse-framing-2026-12-04
OUT=${OUT:-$PDIR/legs-size-wall-two-sided.txt}
PORT=${MC_PORT_ORIGIN:-http://127.0.0.1:3097}

code=$(curl -s -o /dev/null -w '%{http_code}' -m 5 -X POST "$PORT/metadata" \
  -H 'Content-Type: application/json' -d '{"query":"query{ __typename }"}')
if [ "$code" = "000" ]; then
  echo "PORT_UNREACHABLE=$PORT http=$code" | tee "$OUT"
  exit 4
fi
echo "PORT_PRECHECK=http=$code" > "$OUT"
MC_PORT_ORIGIN="$PORT" python3 "$PDIR/capture-size-wall-two-sided.py" >> "$OUT" 2>&1
echo "CAPTURE_RC=$?" >> "$OUT"
tail -20 "$OUT"
