#!/usr/bin/env bash
# Wait for a window where no canonical leg owns nudge_ui_parity, then re-measure the PR live family
# (PR-86/87/88 among them) against THIS lane build, which now carries today's main.
#
# Verdicts are read from /tmp/pr88-live.log markers, never from this wrapper's exit code. The script prints a
# heartbeat per poll because a silent helper gets reaped.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
CAPS=$WT/rust/parity/permissions/2026-12-06
LOG=/tmp/pr88-live.log
QLOG=/tmp/dt-pr88-live.log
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

echo "$(date -u +%H:%M:%S) WAIT_START pid=$$ port=$LANE_PORT" >> "$QLOG"
polls=0
while busy; do
  polls=$((polls + 1))
  [ $((polls % 6)) -eq 0 ] && echo "$(date -u +%H:%M:%S) HEARTBEAT polls=$polls marker=$([ -f /tmp/nudge-harness-live ] && echo present || echo absent) gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')" >> "$QLOG"
  [ "$polls" -ge 240 ] && { echo "$(date -u +%H:%M:%S) GIVE_UP polls=$polls" >> "$QLOG"; exit 6; }
  sleep 30
done
echo "$(date -u +%H:%M:%S) CLEAR polls=$polls - running the merged-build live pass" >> "$QLOG"

LANE_PORT=$LANE_PORT sh "$CAPS/boot-port.sh" >> "$LOG" 2>&1
say "BOOT_RC=$? listener=$(listening "$LANE_PORT")"
[ -n "$(listening "$LANE_PORT")" ] || { say "ABORT no_port_listening"; exit 5; }

export NUDGE_PORT_ORIGIN="http://127.0.0.1:$LANE_PORT"
export NUDGE_PORT_TOKEN_FILE=/tmp/pr-lane/port-token.json
export NUDGE_PARITY_DB=nudge_ui_parity
say "LIVE_ENV origin=$NUDGE_PORT_ORIGIN parity_db=$NUDGE_PARITY_DB token_present=$([ -f "$NUDGE_PORT_TOKEN_FILE" ] && echo yes || echo NO)"

# `--ledger` is not optional here: the emitter's default baseline is the census copy, which now holds ZERO
# `| PR-` rows, so an unpointed `--check` compares every row against an empty ledger and cannot raise a
# regression - the reading looks clean because nothing is left to contradict it.
python3 "$WT/rust/parity/permissions/emit-permission-rows.py" --check --live \
  --ledger "$WT/rust/parity/permissions/ledger-rows.md" \
  --json /tmp/pr88-rows.json > /tmp/pr88-rows.md 2>/tmp/pr88-rows-err.txt
say "EMIT_RC=$? $(grep '^PR_TALLY' /tmp/pr88-rows.md)"
grep -E '^PR_LIVE |^PR_LIVE_TOKEN |^PR_RLS |^PR_RLS_ABORTED=|^PR_RLS_RUN_FAILED=|^PR_FIELD |^PR_CEILINGED' /tmp/pr88-rows-err.txt \
  | while read -r l; do say "STAMP $l"; done
say "TARGET_ROWS=$(grep -oE '"id": "PR-(86|87|88|90|122)", "state": "[A-Z-]+"' /tmp/pr88-rows.md 2>/dev/null | tr '\n' ' ')"
python3 - <<'PY' >> "$LOG" 2>&1
import json
want = {"PR-86", "PR-87", "PR-88", "PR-90", "PR-122"}
rows = json.load(open("/tmp/pr88-rows.json"))
rows = rows.get("rows") if isinstance(rows, dict) else rows
for r in rows or []:
    if r.get("id") in want:
        print("ROW %s %s | %s" % (r.get("id"), r.get("state"), str(r.get("note") or r.get("reason") or "")[:110]))
print("ROWS_TOTAL=%s" % len(rows or []))
PY
if grep -q 'PR_LIVE=REFUSED' /tmp/pr88-rows.md; then
  say "RENDER_SKIPPED_REFUSED=1 - the live pass was refused, tracked ledger-rows.md left as it was"
  pid=$(listening "$LANE_PORT"); [ -n "$pid" ] && kill "$pid" 2>>"$LOG" && say "PORT_STOPPED=$pid"
  say "LIVE_DONE refused=1"; exit 4
fi
python3 "$WT/rust/tools/check-ledger-grammar.py" "$WT/rust/parity/permissions/ledger-rows.md" \
  > /tmp/pr88-grammar.txt 2>&1
say "GRAMMAR_RC=$? $(grep '^LEDGER_GRAMMAR|' /tmp/pr88-grammar.txt)"
pid=$(listening "$LANE_PORT")
[ -n "$pid" ] && kill "$pid" 2>>"$LOG" && say "PORT_STOPPED=$pid"
say "LIVE_DONE"
