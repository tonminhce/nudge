#!/bin/sh
# Core-plane half of the error-envelope capture: the five `core/contentType` rows and the two auth
# rows measured against /graphql on both sides, so the metadata and core writers are not merged
# into one number. Port side uses the published :3000 instance the differ measures.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-errors-aa-2026-12-04
PORT_ORIGIN=${PORT_ORIGIN:-http://127.0.0.1:3000}
REF_CREDS=${REF_CREDS:-/tmp/nudge-ref-creds.json}
PORT_TOKEN=/tmp/aab-core-port-token.json
LOGIN_TOKEN=/tmp/aab-core-login-token.json
REF_TOKEN=/tmp/aab-core-ref-token.json
LOG=${LOG:-/tmp/aab-core-leg.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
cleanup() { rm -f "$PORT_TOKEN" "$LOGIN_TOKEN" "$REF_TOKEN"; }
trap cleanup EXIT INT TERM

say "CORE_LEG_START=$(date -u +%FT%TZ)"
say "PORT_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' --max-time 8 "$PORT_ORIGIN/healthz")"
say "REF_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' --max-time 12 \
  -H "Host: $(python3 -c "import json;print(json.load(open('$REF_CREDS'))['origin'].split('://',1)[1])")" \
  http://127.0.0.1:3001/healthz)"

python3 "$WT/rust/tools/mint-port-token.py" "$PORT_ORIGIN" "$PORT_TOKEN" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"
python3 "$PDIR/mint-login-token.py" "$PORT_TOKEN" "$LOGIN_TOKEN" >> "$LOG" 2>&1
say "MINT_LOGIN_RC=$?"
python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"

python3 "$PDIR/probe-core-errors.py" "$PORT_TOKEN" "$LOGIN_TOKEN" \
  > "$PDIR/port-core-errors.txt" 2>&1
say "PROBE_PORT_RC=$?"
python3 "$PDIR/probe-core-errors.py" "$REF_TOKEN" "$LOGIN_TOKEN" \
  > "$PDIR/reference-core-errors.txt" 2>&1
say "PROBE_REF_RC=$?"
say "CORE_LEG_DONE=$(date -u +%FT%TZ)"
