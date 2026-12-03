#!/usr/bin/env bash
# Boot a read-only capture server from this worktree on a free port.
# The env file carries the parity database and signing keys; nothing here prints a secret.
set -uo pipefail
PORT="${PORT:-3051}"
BIN="${BIN:-/tmp/nudge-target-meta-converge/debug/nudge-server}"
ENV_FILE="${ENV_FILE:-/tmp/nudge-server.env}"
LOG="${LOG:-/tmp/mc-port-server.log}"

if [ ! -x "$BIN" ]; then
  echo "NO_BINARY=$BIN"
  exit 1
fi

set -a
. "$ENV_FILE"
set +a
export NODE_PORT="$PORT"
export SERVER_URL="http://127.0.0.1:$PORT"

nohup "$BIN" > "$LOG" 2>&1 &
echo "$!" > /tmp/mc-port-server.pid
echo "PID=$(cat /tmp/mc-port-server.pid) PORT=$PORT LOG=$LOG"

for _ in $(seq 1 60); do
  code=$(curl -s -o /dev/null -w '%{http_code}' -X POST "http://127.0.0.1:$PORT/metadata" \
    -H 'content-type: application/json' -d '{"query":"query{ __typename }"}' 2>/dev/null)
  if [ "$code" = "200" ] || [ "$code" = "401" ]; then
    echo "PORT_READY=1 HTTP=$code"
    curl -s -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' \
      -d '{"query":"query{ __typename }"}'
    echo
    exit 0
  fi
  sleep 2
done

echo "PORT_READY=0"
tail -20 "$LOG"
exit 1
