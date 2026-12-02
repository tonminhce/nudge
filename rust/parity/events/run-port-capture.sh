#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
env_file="${NUDGE_META_EVENT_ENV:-/tmp/nudge-meta-event.env}"
port="${NODE_PORT:-3041}"

set -a
. "$env_file"
set +a

export NODE_PORT="$port"
export SERVER_URL="http://127.0.0.1:${port}"
export FRONTEND_URL="http://127.0.0.1:${port}"
export NUDGE_APP_URL="http://127.0.0.1:${port}"

if [ ! -x target/debug/nudge-server ]; then
  cargo build -j 2 -p nudge-server --bin nudge-server
fi

./target/debug/nudge-server > /tmp/nudge-meta-event-server.log 2>&1 &
server_pid=$!
trap 'kill "$server_pid" >/dev/null 2>&1 || true' EXIT

for _ in $(seq 1 90); do
  if python3 -c "
import socket,sys
with socket.socket() as probe:
    probe.settimeout(0.5)
    sys.exit(0 if probe.connect_ex(('127.0.0.1', int('$port'))) == 0 else 1)
" 2>/dev/null; then
    break
  fi
  sleep 1
done

python3 parity/events/capture-port-metadata-events.py
