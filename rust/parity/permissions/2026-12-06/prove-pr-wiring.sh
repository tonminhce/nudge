#!/bin/bash
# Prove the PR leg resolves to the permissions copy and judges the region that actually exists.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
cd "$WT" || exit 3
OUT=/tmp/pr-wire-offline.txt
: > "$OUT"
tmp_json=$(mktemp)
python3 rust/parity/permissions/emit-permission-rows.py --json "$tmp_json" \
  --ledger rust/parity/permissions/ledger-rows.md > "$OUT" 2>&1
echo "LEG_RC=$?" >> "$OUT"
grep -E '^PR_(TALLY|LIVE|IDS|REGRESSION|MOVEMENT)' "$OUT" | head -6 >> /tmp/pr-wire-marks.txt
python3 rust/tools/check-ledger-grammar.py rust/parity/permissions/ledger-rows.md rust/UI_PARITY.md >> "$OUT" 2>&1
echo "GRAMMAR_RC=$?" >> "$OUT"
rm -f "$tmp_json"
grep -E '^(LEG_RC=|GRAMMAR_RC=|PR_TALLY|inside_rows|bad_state|violations)' "$OUT" | tr '\n' ' '
