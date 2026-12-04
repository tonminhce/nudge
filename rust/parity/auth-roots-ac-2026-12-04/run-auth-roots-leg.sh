#!/bin/sh
# Reference-side capture for the auth roots the port still stubs (task #309 support, batch AC).
#
# Read-only by construction: the signature cells are refused by the reference before execution
# (omitted required argument, unknown argument name, or a literal whose type the declared argument
# rejects), the shape cells are `__type` introspection, and the answer cells are Query documents only.
# No token value is written to any capture and the token file is removed on exit.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/auth-roots-ac-2026-12-04
REF_CREDS=${NUDGE_REF_CREDS:-/tmp/nudge-ref-creds.json}
REF_TOKEN=/tmp/acc-ref-token.json
LOG=${LOG:-/tmp/acc-auth-roots.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
for tool in curl python3; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -r "$REF_CREDS" ] || { say "REF_CREDS_MISSING=$REF_CREDS"; exit 3; }

python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"
trap 'rm -f "$REF_TOKEN"' EXIT INT TERM
[ -s "$REF_TOKEN" ] || { say "REF_TOKEN_ABSENT=1"; exit 1; }

for plane in Query Mutation; do
  python3 "$PDIR/probe-auth-roots.py" "$REF_TOKEN" "$plane" \
    > "$PDIR/reference-$plane.txt" 2>&1
  say "PROBE_${plane}_RC=$?"
done
python3 "$PDIR/probe-root-shapes.py" "$REF_TOKEN" > "$PDIR/reference-shapes.txt" 2>&1
say "SHAPES_RC=$?"
python3 "$PDIR/probe-answer-cells.py" "$REF_TOKEN" > "$PDIR/reference-answer-cells.txt" 2>&1
say "ANSWER_CELLS_RC=$?"
rm -f "$REF_TOKEN"
say "REF_TOKEN_REMOVED=1"
say "TOKEN_LEAK_FILES=$(grep -rl 'eyJ' "$PDIR" 2>/dev/null | wc -l | tr -d ' ')"
say "AUTH_ROOTS_LEG_DONE=$(date -u +%FT%TZ)"
