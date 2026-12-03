#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/../.."
env_file="${NUDGE_QUEUE_EVENT_ENV:-/tmp/nudge-meta-event.env}"
port="${NODE_PORT:-3041}"
target="${CARGO_TARGET_DIR:-$PWD/target}"

set -a
. "$env_file"
set +a

export NODE_PORT="$port"
export NUDGE_META_PORT="$port"
export SERVER_URL="http://127.0.0.1:${port}"
export FRONTEND_URL="http://127.0.0.1:${port}"
export NUDGE_APP_URL="http://127.0.0.1:${port}"

bin="${target}/debug/nudge-server"
worker_bin="${target}/debug/nudge-worker"
cargo build -j 2 -p nudge-server --bin nudge-server
cargo build -j 2 -p nudge-server --bin nudge-worker

"$bin" > /tmp/nudge-queue-job-server.log 2>&1 &
server_pid=$!
"$worker_bin" > /tmp/nudge-queue-job-worker.log 2>&1 &
worker_pid=$!
trap 'kill "$server_pid" "$worker_pid" >/dev/null 2>&1 || true' EXIT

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

for _ in $(seq 1 60); do
  if grep -q "nudge worker consuming" /tmp/nudge-queue-job-worker.log 2>/dev/null; then
    break
  fi
  sleep 1
done
grep -q "nudge worker consuming" /tmp/nudge-queue-job-worker.log || echo "worker did not start consuming"

capture_rc=0
python3 parity/events/capture-port-queue-job-frames.py || capture_rc=$?

psql "${PG_DATABASE_URL}" -tAc \
  "DELETE FROM core.\"queueJob\" WHERE name = 'webhook-metadata-event-batch' AND payload::text LIKE '%metadata.view.created%'" \
  >/dev/null

exit "$capture_rc"
