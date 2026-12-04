#!/bin/sh
# Reference side only: mint, probe the read-only reference, save the capture, remove the token.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/auth-roots-2026-12-04
REF_TOKEN=/tmp/mc-ar-ref-token-only.json
LOG=${LOG:-/tmp/mc-ref-roots-leg.log}
: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
python3 "$WT/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"
ORIGIN=$(python3 -c "import json;print(json.load(open('$REF_TOKEN'))['origin'].split('://',1)[1])")
say "REF_HEALTH=http=$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 -H "Host: $ORIGIN" http://127.0.0.1:3001/healthz)"
python3 "$PDIR/probe-auth-roots.py" "$REF_TOKEN" /metadata "http://127.0.0.1:3001" \
  > "$PDIR/reference-auth-roots.txt" 2>&1
say "PROBE_REF_RC=$?"
rm -f "$REF_TOKEN"
say "TOKEN_REMOVED=1"
say "REF_ROOTS_DONE=$(date -u +%FT%TZ)"
