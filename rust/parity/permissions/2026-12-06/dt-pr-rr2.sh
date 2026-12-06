#!/usr/bin/env bash
# Second live pass of the PR family, after the enforcement leg stopped asking for a field neither plane declares.
#
# What this pass has to answer, in order: did `upsertObjectPermissions` persist its read-off row
# (`PR_RLS_PERSISTED obj_perm_read_off=1`), and did the engine then exclude rows
# (`PR_RLS_EXCLUDED control>0 narrow>0`)? If both, PR-86/87/88 are measured CLOSED and the cause line says
# `enforcement_answers`. If the write lands and the exclusions are 0, the cause line says
# `runtime_admits_what_the_rule_excludes` and the fail-closed change goes into the enforcement caller.
#
# Verdicts come from the markers in $LOG, never from this wrapper's exit code. A heartbeat prints every few
# polls because a silent helper gets reaped. Builds low-footprint beside a live harness: lane target dir, -j 1.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
CAPS=$WT/rust/parity/permissions/2026-12-06
TAG=${RUN_TAG:-rr2}
LOG=/tmp/dt-$TAG.log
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

say "RR2_START pid=$$ port=$LANE_PORT tip=$(git -C "$WT" rev-parse --short HEAD) tree_dirty=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"
say "PLANE docker_info_rc=$(docker info >/dev/null 2>&1; echo $?) pg=$(pg_isready -h 127.0.0.1 -p 5432 >/dev/null 2>&1; echo $?) ref3001=$(curl -s -o /dev/null -w '%{http_code}' -m 5 http://127.0.0.1:3001/healthz)"

( cd "$WT/rust" && CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity cargo build -j 1 --bin nudge-server ) \
  >> "$LOG" 2>&1
build_rc=$?
say "BUILD_RC=$build_rc bin_mtime=$(stat -f '%Sm' -t '%H:%M:%S' /tmp/nudge-target-permissions-parity/debug/nudge-server 2>/dev/null) operand_in_object=$(awk '/^const OBJECT_FIELD_TYPES/,/^\];/' "$WT/rust/crates/server/src/metadata/api/selection.rs" | grep -c '"operand"') operand_in_scalar=$(awk '/^const SCALAR_FIELD_TYPES/,/^\];/' "$WT/rust/crates/server/src/metadata/api/selection.rs" | grep -c '"operand"')"
[ "$build_rc" = 0 ] || { say "ABORT build_failed_rc=$build_rc"; exit 7; }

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
  --json /tmp/dt-$TAG-rows.json > /tmp/dt-$TAG-rows.md 2>/tmp/dt-$TAG-rows-err.txt
say "EMIT_RC=$? $(grep -o 'PR_TALLY.*' /tmp/dt-$TAG-rows.md | head -1)"
grep -E '^PR_LIVE |^PR_LIVE_TOKEN |^PR_RLS|^PR_FIELD |^PR_CEILINGED|^PR_PRECONDITION_ROWS' /tmp/dt-$TAG-rows-err.txt \
  | while read -r l; do say "STAMP ${l:0:300}"; done
ROWS_JSON=/tmp/dt-$TAG-rows.json python3 - <<'PY' >> "$LOG" 2>&1
import json, os
want = {"PR-86", "PR-87", "PR-88", "PR-89", "PR-90", "PR-122"}
rows = json.load(open(os.environ["ROWS_JSON"]))
rows = rows.get("rows") if isinstance(rows, dict) else rows
tally = {}
for r in rows or []:
    if r.get("id") in want:
        print("ROW %s %s | %s" % (r.get("id"), r.get("state"),
                                  str(r.get("note") or r.get("reason") or "")[:120]))
        if r.get("id") in ("PR-86", "PR-87", "PR-88"):
            print("   PORT %s" % str(r.get("port"))[:220])
    tally[r.get("state")] = tally.get(r.get("state"), 0) + 1
print("ROWS_TOTAL=%s TALLY=%s" % (len(rows or []), tally))
PY
python3 "$WT/rust/tools/check-ledger-grammar.py" "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/dt-$TAG-grammar.txt 2>&1
say "GRAMMAR_RC=$? $(grep '^LEDGER_GRAMMAR|' /tmp/dt-$TAG-grammar.txt | head -1)"
pid=$(listening "$LANE_PORT")
[ -n "$pid" ] && kill "$pid" 2>>"$LOG" && say "PORT_STOPPED=$pid"
say "RR2_DONE"
