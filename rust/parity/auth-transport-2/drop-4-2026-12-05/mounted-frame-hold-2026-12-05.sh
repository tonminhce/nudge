#!/bin/sh
# Hold the mounted-frame suite until no canonical gate harness is alive, then run it.
set -u
D=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport/rust/parity/auth-transport-2/drop-4-2026-12-05
LOG=$D/mounted-frame-hold-2026-12-05-run2.log
MAX_MINUTES=110
echo "$(date -u +%FT%TZ) HOLD_START armed_after_the_readiness_tip" > "$LOG"
waited=0
while [ "$waited" -lt "$MAX_MINUTES" ]; do
  ws=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  gb=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')
  if [ "$ws" -eq 0 ] && [ "$gb" -eq 0 ]; then
    echo "$(date -u +%FT%TZ) GATE_CLEAR waited_min=$waited" | tee -a "$LOG"
    break
  fi
  [ $((waited % 5)) -eq 0 ] && echo "$(date -u +%FT%TZ) HOLDING ws=$ws gate=$gb cargo=$(pgrep -x cargo | wc -l | tr -d ' ')" | tee -a "$LOG"
  sleep 60
  waited=$((waited + 1))
done
if [ "$waited" -ge "$MAX_MINUTES" ]; then
  echo "$(date -u +%FT%TZ) HOLD_TIMEOUT after ${MAX_MINUTES}m" | tee -a "$LOG"
  exit 1
fi
sh "$D/mounted-frame-flip-2026-12-05.sh" >> "$LOG" 2>&1
echo "MOUNTED_DRIVER_RC=$?" >> "$LOG"
tail -20 "$LOG"
