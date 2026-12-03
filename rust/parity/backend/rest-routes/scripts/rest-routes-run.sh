set -u
export PATH="/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:/bin:/usr/bin:/usr/local/bin:/sbin:/usr/sbin"
SRC=/Users/tonminh-mac/Documents/GitHub/nudge/rust/target
DST=/tmp/nudge-target-rest-routes
LOG=/tmp/rest-routes-run.log
: > "$LOG"

/bin/date -u "+warm_start=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
if [ ! -d "$DST" ]; then
  /bin/cp -Rc "$SRC" "$DST" >> "$LOG" 2>&1
  echo "WARM_RC=$?" >> "$LOG"
else
  echo "WARM_SKIPPED=dir exists (reusing the previous clonefile copy)" >> "$LOG"
fi
/usr/bin/du -sh "$DST" >> "$LOG" 2>&1
/usr/bin/df -h /System/Volumes/Data | /usr/bin/tail -1 | /usr/bin/awk '{print "free_after_warm="$4}' >> "$LOG"

bash /tmp/rest-routes-gate.sh > /tmp/rest-routes-gate.stdout 2>&1
echo "GATE_SCRIPT_RC=$?" >> "$LOG"
/usr/bin/grep -E "^(CHECK|FMT|CLIPPY|WS_CLIPPY|TEST)_RC=|running [0-9]+ test|test result:" /tmp/rest-routes-gate.log >> "$LOG" 2>&1

bash /tmp/rest-routes-livecheck.sh > /tmp/rest-routes-livecheck.stdout 2>&1
echo "LIVECHECK_SCRIPT_RC=$?" >> "$LOG"
/usr/bin/grep -E "^(BUILD|MINT|OPENAPI_PROBE|CAPTURE|SEGORDER_BOTH_LEGS|PORT_PROBE)_RC=|READY=|BINARY_|listener_pid=|KILLED=" /tmp/rest-routes-livecheck.log >> "$LOG" 2>&1

/bin/date -u "+run_done=%Y-%m-%dT%H:%M:%SZ" >> "$LOG"
/usr/bin/tail -30 "$LOG"
