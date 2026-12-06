#!/bin/sh
# Boot the lane's rebuilt nudge-server on a lane-owned port against nudge_ui_parity.
set -u
WT=$(cd "$(dirname "$0")/../../../.." && pwd)
BIN=/tmp/nudge-target-dto-field-parity/debug/nudge-server
LOG=/tmp/dt-server-3102.log
PORT=3102

if [ ! -x "$BIN" ]; then
  echo "BIN_MISSING=$BIN"
  exit 3
fi
if [ "$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t | wc -l | tr -d ' ')" != "0" ]; then
  echo "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t | tr '\n' ' ')"
  exit 4
fi

set -a
. /tmp/nudge-server-ui-parity.env
set +a
export NODE_PORT=$PORT
export SERVER_URL="http://127.0.0.1:$PORT"
export SKIP_MIGRATIONS=true
export RUST_LOG=${RUST_LOG:-warn}

cd "$WT" || exit 5
nohup "$BIN" > "$LOG" 2>&1 < /dev/null &
echo "BOOT_PID=$!"
i=0
while [ $i -lt 40 ]; do
  if [ "$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t | wc -l | tr -d ' ')" != "0" ]; then
    echo "LISTENING=$PORT after_polls=$i"
    exit 0
  fi
  i=$((i + 1))
  sleep 1
done
echo "NOT_LISTENING after=$i polls"
tail -20 "$LOG"
exit 6
