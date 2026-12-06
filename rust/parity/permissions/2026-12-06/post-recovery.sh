#!/bin/bash
# One unattended pass once Postgres/Redis/the reference return: boot the lane port, re-capture both sides,
# regenerate the RLS contract, score the rows live, render them in ledger grammar, validate the grammar.
#
# Order matters: the captures must be newer than the binary the port runs, and the emitter's --live guard
# refuses while a canonical harness leg is live - so the harness check is first, not per step.
set +e
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
LOG=/tmp/pr-lane/post-recovery.log
LANE=rust/parity/permissions/2026-12-06

{
  date -u +%FT%TZ
  LIVE=$(pgrep -f 'test-workspac[e].sh' | tr '\n' ' ')
  echo "LIVE_HARNESS=${LIVE:-none}"
  [ -n "$LIVE" ] && { echo "ABORT=harness-live"; exit 9; }
  for p in 5432 6379 3001; do
    echo "PORT_$p=$(lsof -nP -iTCP:$p -sTCP:LISTEN -t 2>/dev/null | head -1)"
  done

  # The :3074 server from the 12:29 pass is still listening and points at a host that was down; any reading
  # taken through it is garbage, so it is stopped by PID before the fresh boot.
  OLD=$(lsof -nP -iTCP:3074 -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
  if [ -n "$OLD" ]; then
    echo "KILLING_STALE_PORT=$OLD"
    for pid in $OLD; do kill "$pid" 2>/dev/null; done
    sleep 3
  fi

  # Not "any cargo on the box" - sibling lanes build constantly and a gate on that would never open. The
  # conditions that matter are the gate's own: a live batch wrapper, and a test binary running out of the
  # canonical rust/target (an orphaned leg keeps writing the gate log after its wrapper dies).
  GATE=$(pgrep -f 'gate-batc[h]' | tr '\n' ' ')
  CANON=$(pgrep -f 'nudge/rust/target/debug/deps/nudge_server' | tr '\n' ' ')
  echo "GATE_WRAPPER=${GATE:-none} CANONICAL_TEST_BINARY=${CANON:-none} CARGO_TOTAL=$(pgrep -x cargo | wc -l | tr -d ' ')"
  if [ -n "$GATE" ] || [ -n "$CANON" ]; then
    echo "ABORT=gate-or-orphaned-leg-live"
    exit 9
  fi

  BIN=/tmp/nudge-target-permissions-parity/debug/nudge-server
  # Publishing rows scored from an unverified binary is the failure this lane is supposed to catch, so the
  # verify chain must have closed green first.
  if ! grep -q '^BASE_RC=0$' /tmp/pr-lane/verify.log 2>/dev/null; then
    echo "ABORT=verify-chain-not-green"
    grep -E '^(BASE_RC|NEIGHBOUR|FLIP_F[12]_RC|BUILD_RC)=' /tmp/pr-lane/verify.log 2>/dev/null | tr '\n' ' '
    echo ""
    exit 9
  fi
  echo "VERIFY_GREEN=1"
  echo "BIN_PRESENT=$([ -x "$BIN" ] && echo yes || echo no) BIN_MTIME=$(stat -f %Sm -t %FT%T "$BIN" 2>/dev/null)"
  echo "GIT_HEAD=$(git -C "$WT" rev-parse --short HEAD) DIRTY=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"

  # The guard cases create and `rm -f` the live marker, so the path is confined to a scratch file even here.
  echo "--- harness db guard selftest ---"
  NUDGE_HARNESS_LIVE_MARKER=/tmp/pr-lane/harness-live-marker \
    bash "$WT/rust/tools/test-harness-db-guard.sh" 2>&1 | tail -10
  echo "GUARD_RC=${PIPESTATUS[0]}"

  echo "--- boot ---"
  sh "$WT/$LANE/boot-port.sh" 2>&1 | tail -12
  echo "BOOT_RC=${PIPESTATUS[0]}"

  echo "--- capture (both sides, fresh ref token, refuses on a dead token) ---"
  sh "$WT/$LANE/capture-all.sh" > /tmp/pr-lane/capture.log 2>&1
  echo "CAPTURE_RC=$?"
  grep -E 'RC=|REF_TOKEN_|CAPTURE_DONE|_PORT_RC' /tmp/pr-lane/capture.log | tr '\n' ' '
  echo ""
  for f in "$WT"/$LANE/legs-*.txt; do
    printf 'ART %s lines=%s mtime=%s\n' "$(basename "$f")" "$(wc -l < "$f" | tr -d ' ')" "$(stat -f %Sm -t %H:%M:%S "$f")"
  done

  echo "--- rls contract ---"
  sh /tmp/pr-lane/run-rls.sh 2>&1 | tail -14
  echo "RLS_RC=${PIPESTATUS[0]}"

  echo "--- live scoring pass ---"
  cd "$WT" || exit 9
  python3 rust/parity/permissions/emit-permission-rows.py --live \
    --json rust/parity/permissions/pr-rows.json > /tmp/pr-lane/emit-live.log 2>&1
  echo "EMIT_RC=$?"
  tail -6 /tmp/pr-lane/emit-live.log

  echo "--- render + grammar ---"
  python3 "$WT/$LANE/render-rows-md.py" rust/parity/permissions/pr-rows.json \
    rust/parity/permissions/ledger-rows.md > /tmp/pr-lane/render.log 2>&1
  echo "RENDER_RC=$? :: $(grep ROWS= /tmp/pr-lane/render.log)"
  python3 rust/tools/check-ledger-grammar.py rust/parity/permissions/ledger-rows.md rust/UI_PARITY.md \
    2>&1 | tail -8
  python3 -c "
from collections import Counter
rows=[l for l in open('rust/parity/permissions/ledger-rows.md') if l.startswith('| PR-')]
print('PUBLISHED_TALLY rows=%s %s' % (len(rows), dict(Counter(l.split('|')[2].strip() for l in rows))))
"
  echo "POST_RECOVERY_DONE $(date -u +%FT%TZ)"
} >> "$LOG" 2>&1
