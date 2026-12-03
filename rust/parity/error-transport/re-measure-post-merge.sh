#!/bin/sh
# Re-measure the error transport against the merged tree (main at refs/heads/main).
# Build, restart the lane server on :3022, re-run all three port legs, diff each
# against the stored reference captures, then run the quality legs.
# Verdicts are echoed into the logs as rc markers; the logs are the record.
set -u
lane=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/error-code-transport
par="$lane/rust/parity/error-transport"
log=/tmp/et-postmerge-run.log
: > "$log"
export CARGO_TARGET_DIR=/tmp/nudge-target-error-code-transport
cd "$par" || exit 9

echo "=== build (merged tree) ===" >> "$log"
( cd "$lane/rust" && cargo build -j 2 -p nudge-server --bin nudge-server ) >> "$log" 2>&1
echo "build_rc=$?" >> "$log"

old=$( /usr/sbin/lsof -nP -iTCP:3022 -sTCP:LISTEN -t 2>/dev/null | head -1 )
if [ -n "$old" ]; then
  exe=$( ps -o comm= -p "$old" 2>/dev/null )
  case "$exe" in
    /tmp/nudge-target-error-code-transport/debug/nudge-server)
      echo "stopping lane server pid $old" >> "$log"
      /bin/kill "$old"
      ;;
    *) echo "pid $old is not this lane's binary ($exe), leaving it" >> "$log" ;;
  esac
fi
i=0
while /usr/sbin/lsof -nP -iTCP:3022 -sTCP:LISTEN -t >/dev/null 2>&1; do
  i=$((i + 1))
  [ "$i" -gt 30 ] && break
  sleep 1
done

LANE_PORT=3022 LANE_LOG=/tmp/et-port-3022.log nohup ./run-port-server.sh >/dev/null 2>&1 &
i=0
until /usr/sbin/lsof -nP -iTCP:3022 -sTCP:LISTEN -t >/dev/null 2>&1; do
  i=$((i + 1))
  if [ "$i" -gt 120 ]; then
    echo "server_boot=timeout" >> "$log"
    tail -20 /tmp/et-port-3022.log >> "$log"
    exit 8
  fi
  sleep 1
done
echo "server_boot=ok after ${i}s" >> "$log"

echo "=== mint live token ===" >> "$log"
python3 mint-port-token.py --creds /tmp/nudge-parity-creds.json \
  --workspace-id 225e7928-607e-438c-b6c2-950a7b675206 --out /tmp/et-port-token-5.json >> "$log" 2>&1
echo "mint_rc=$?" >> "$log"

echo "=== port main battery ===" >> "$log"
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token-5.json --out port-after-merge.json >> "$log" 2>&1
echo "port_battery_rc=$?" >> "$log"

echo "=== port expired leg ===" >> "$log"
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token-5.json --expired-token-file /tmp/et-port-token-2.json \
  --states expired --out port-after-merge-expired.json >> "$log" 2>&1
echo "port_expired_rc=$?" >> "$log"

echo "=== port parser battery ===" >> "$log"
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --planes /metadata --states valid --extra-queries parser-cases.json \
  --token-file /tmp/et-port-token-5.json --out parser-after-merge.json >> "$log" 2>&1
echo "port_parser_rc=$?" >> "$log"

echo "=== diffs against the stored reference captures ===" >> "$log"
python3 diff-captures.py ref.json port-after-merge.json --md rows-after-merge.md >> "$log" 2>&1
python3 diff-captures.py ref-expired.json port-after-merge-expired.json --md rows-after-merge-expired.md >> "$log" 2>&1
python3 diff-captures.py parser-ref.json parser-after-merge.json --md parser-rows-after-merge.md >> "$log" 2>&1
echo "diff_rc=$?" >> "$log"

echo "=== quality legs ===" >> "$log"
sh run-quality-legs.sh /tmp/et-legs-merged.log >> "$log" 2>&1
echo "legs_done=see /tmp/et-legs-merged.log" >> "$log"

echo "ALL_DONE" >> "$log"
