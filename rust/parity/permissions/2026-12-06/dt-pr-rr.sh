#!/usr/bin/env bash
# Re-measure the PR live family against a lane build that actually contains the operand registry move.
#
# Why this exists: the previous pass ran `/tmp/nudge-target-permissions-parity/debug/nudge-server` dated
# 21:18:40 local, which predates commit 8979434a (22:09 local) - so its CLOSED readings describe a binary
# without the fix. This leg builds first, records the built sha and binary mtime, then asks the same rows.
#
# Verdicts are read from /tmp/dt-pr-rr.log markers, never from this wrapper's exit code. A heartbeat prints
# every poll because a silent helper gets reaped.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
CAPS=$WT/rust/parity/permissions/2026-12-06
LOG=/tmp/dt-pr-rr.log
LANE_PORT=${LANE_PORT:-3114}
: > "$LOG"
say() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$*" | tee -a "$LOG"; }
listening() { lsof -nP -iTCP:"$1" -sTCP:LISTEN -t 2>/dev/null | head -1; }
busy() {
  [ -f /tmp/nudge-harness-live ] && return 0
  [ "$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')" != "0" ] && return 0
  [ "$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')" != "0" ] && return 0
  [ "$(pgrep -f 'measure-batch-ledg[e]r.sh' | wc -l | tr -d ' ')" != "0" ] && return 0
  [ "$(pgrep -f 'debug/deps/nudge_server' | wc -l | tr -d ' ')" != "0" ] && return 0
  return 1
}

say "RR_START pid=$$ port=$LANE_PORT tip=$(git -C "$WT" rev-parse --short HEAD) tree_clean=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"
say "PLANE docker_info_rc=$(docker info >/dev/null 2>&1; echo $?) pg=$(pg_isready -h 127.0.0.1 -p 5432 >/dev/null 2>&1; echo $?) ref3001=$(curl -s -o /dev/null -w '%{http_code}' -m 5 http://127.0.0.1:3001/healthz)"

# Build the leg's own binary, low footprint beside a possibly-live harness: lane target dir, -j 1.
( cd "$WT/rust" && CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity cargo build -j 1 --bin nudge-server ) \
  >> "$LOG" 2>&1
operand_in_object=$(awk '/^const OBJECT_FIELD_TYPES/,/^\];/' "$WT/rust/crates/server/src/metadata/api/selection.rs" | grep -c '"operand"')
say "BUILD_RC=$? bin_mtime=$(stat -f '%Sm' -t '%H:%M:%S' /tmp/nudge-target-permissions-parity/debug/nudge-server 2>/dev/null) operand_in_object=$operand_in_object operand_in_scalar=$(awk '/^const SCALAR_FIELD_TYPES/,/^\];/' "$WT/rust/crates/server/src/metadata/api/selection.rs" | grep -c '"operand"')"

polls=0
while busy; do
  polls=$((polls + 1))
  [ $((polls % 4)) -eq 0 ] && say "HEARTBEAT polls=$polls marker=$([ -f /tmp/nudge-harness-live ] && echo present || echo absent) gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')"
  [ "$polls" -ge 200 ] && { say "GIVE_UP polls=$polls"; exit 6; }
  sleep 30
done
say "CLEAR polls=$polls - booting the lane port"

LANE_PORT=$LANE_PORT sh "$CAPS/boot-port.sh" >> "$LOG" 2>&1
say "BOOT_RC=$? listener=$(listening "$LANE_PORT")"
[ -n "$(listening "$LANE_PORT")" ] || { say "ABORT no_port_listening"; exit 5; }

export NUDGE_PORT_ORIGIN="http://127.0.0.1:$LANE_PORT"
export NUDGE_PORT_TOKEN_FILE=/tmp/pr-lane/port-token.json
export NUDGE_PARITY_DB=nudge_ui_parity

python3 "$WT/rust/parity/permissions/emit-permission-rows.py" --check --live \
  --ledger "$WT/rust/parity/permissions/ledger-rows.md" \
  --json /tmp/dt-rr-rows.json > /tmp/dt-rr-rows.md 2>/tmp/dt-rr-rows-err.txt
say "EMIT_RC=$? $(grep -o 'PR_TALLY[^\\n]*' /tmp/dt-rr-rows.md | head -1)"
grep -E '^PR_LIVE |^PR_LIVE_TOKEN |^PR_RLS |^PR_FIELD |^PR_CEILINGED|^PR_PRECONDITION_ROWS' /tmp/dt-rr-rows-err.txt \
  | while read -r l; do say "STAMP ${l:0:220}"; done
python3 - <<'PY' >> "$LOG" 2>&1
import json
want = {"PR-86", "PR-87", "PR-88", "PR-89", "PR-90", "PR-122"}
rows = json.load(open("/tmp/dt-rr-rows.json"))
rows = rows.get("rows") if isinstance(rows, dict) else rows
for r in rows or []:
    if r.get("id") in want:
        print("ROW %s %s | %s" % (r.get("id"), r.get("state"), str(r.get("note") or r.get("reason") or "")[:120]))
print("ROWS_TOTAL=%s" % len(rows or []))
PY
python3 "$WT/rust/tools/check-ledger-grammar.py" "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/dt-rr-grammar.txt 2>&1
say "GRAMMAR_RC=$? $(grep '^LEDGER_GRAMMAR|' /tmp/dt-rr-grammar.txt | head -1)"
pid=$(listening "$LANE_PORT")
[ -n "$pid" ] && kill "$pid" 2>>"$LOG" && say "PORT_STOPPED=$pid"
say "RR_DONE"
