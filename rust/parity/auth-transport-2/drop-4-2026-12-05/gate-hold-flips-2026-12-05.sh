#!/bin/sh
# Hold the two remaining flip suites until the canonical gate's harness is off the machine.
#
# A gate harness needs the RAM headroom to finish and it is the only thing that decides what gets
# published, so a lane build must not start while one is alive. Gate BH was already lost once this way
# after BI's harness was OOM-killed. The guard is the same test the coordinator gave:
# pgrep -f 'test-workspac[e].sh' or pgrep -f 'gate-batc[h].sh'. The bracket keeps this waiter's own argv
# from matching its pattern, and pgrep -x would count a sibling lane's cargo anyway.
#
# Nothing here touches the gate's tree: both flip suites edit files inside .worktrees/auth-transport and
# build into /tmp/nudge-target-auth-transport only.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
LOG=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/gate-hold-2026-12-05.log
MAX_MINUTES=110
: > "$LOG"
waited=0
while [ "$waited" -lt "$MAX_MINUTES" ]; do
  ws=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  gb=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')
  if [ "$ws" -eq 0 ] && [ "$gb" -eq 0 ]; then
    echo "$(date -u +%FT%TZ) GATE_CLEAR waited_min=$waited" | tee -a "$LOG"
    break
  fi
  [ $((waited % 5)) -eq 0 ] && echo "$(date -u +%FT%TZ) HOLDING ws=$ws gate=$gb cargo=$(pgrep -x cargo | wc -l | tr -d ' ') pages_free=$(vm_stat | awk '/Pages free/ {print $3}' | tr -d '.')" | tee -a "$LOG"
  sleep 60
  waited=$((waited + 1))
done
if [ "$waited" -ge "$MAX_MINUTES" ]; then
  echo "$(date -u +%FT%TZ) HOLD_TIMEOUT after ${MAX_MINUTES}m, flips not attempted" | tee -a "$LOG"
  exit 1
fi

sh "$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/wire-flip-2026-12-05.sh" \
  >> "$LOG" 2>&1
echo "WIRE_DRIVER_RC=$?" >> "$LOG"
python3 "$WT/rust/parity/auth-transport-2/drop-4-2026-12-05/carrier-flip-2-2026-12-05.py" \
  >> "$LOG" 2>&1
echo "CARRIER2_DRIVER_RC=$?" >> "$LOG"
tail -12 "$LOG"
