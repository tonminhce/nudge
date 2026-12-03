#!/usr/bin/env bash
# Boot THIS lane's server on a second port against the shared parity database so the
# post-fix AI answers can be captured next to the pre-fix ones.
#   usage: ./run-port-server.sh <target-dir> <port> <log>
set -euo pipefail

TARGET="${1:-/tmp/nudge-target-meta-converge}"
PORT="${2:-3110}"
LOG="${3:-/tmp/mc196-server.log}"
BIN="$TARGET/debug/nudge-server"

if [ ! -x "$BIN" ]; then
  printf 'no binary at %s\n' "$BIN" >&2
  exit 1
fi

set -a
source /tmp/nudge-server.env
set +a

NODE_PORT="$PORT" SERVER_URL="http://127.0.0.1:$PORT" \
  SKIP_MIGRATIONS="${SKIP_MIGRATIONS:-1}" \
  "$BIN" >"$LOG" 2>&1 &

echo "PID=$!"
echo "PORT=$PORT LOG=$LOG"
