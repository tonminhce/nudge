#!/bin/sh
# Two-sided capture for the six port-only core roots (#297), read-only on both sides.
#
# Port side runs against the published :3000 instance the differ measures; reference side against
# :3001 with the workspace Host header. Both token files are removed on exit.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-op-extra-aa-2026-12-04
PORT_ORIGIN=${PORT_ORIGIN:-http://127.0.0.1:3000}
PORT_TOKEN=/tmp/aa297-port-token.json
REF_CREDS=${REF_CREDS:-/tmp/nudge-ref-creds.json}
REF_TOKEN=/tmp/aa297-ref-token.json
LOG=${LOG:-/tmp/aa297-op-extra.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
cleanup() { rm -f "$PORT_TOKEN" "$REF_TOKEN"; }
trap cleanup EXIT INT TERM

say "OP_EXTRA_START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
say "PORT_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' --max-time 8 "$PORT_ORIGIN/healthz")"
say "REF_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' --max-time 12 \
  -H "Host: $(python3 -c "import json;print(json.load(open('$REF_CREDS'))['origin'].split('://',1)[1])")" \
  http://127.0.0.1:3001/healthz)"

python3 "$WT/rust/tools/mint-port-token.py" "$PORT_ORIGIN" "$PORT_TOKEN" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"
python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"

python3 "$PDIR/probe-op-extra.py" "$PORT_TOKEN" /graphql > "$PDIR/port-core-op-extra.txt" 2>&1
say "PROBE_PORT_RC=$?"
python3 "$PDIR/probe-op-extra.py" "$REF_TOKEN" /graphql > "$PDIR/reference-core-op-extra.txt" 2>&1
say "PROBE_REF_RC=$?"
python3 "$PDIR/probe-op-extra.py" "$PORT_TOKEN" /metadata > "$PDIR/port-metadata-op-extra.txt" 2>&1
say "PROBE_PORT_METADATA_RC=$?"
python3 "$PDIR/probe-op-extra.py" "$REF_TOKEN" /metadata > "$PDIR/reference-metadata-op-extra.txt" 2>&1
say "PROBE_REF_METADATA_RC=$?"

say "OP_EXTRA_DONE=$(date -u +%FT%TZ)"
