#!/usr/bin/env bash
set -euo pipefail

port="${PORT:-3040}"
bin="${BIN:-/tmp/nudge-target-rest-app-routes/debug/nudge-server}"
log="${LOG:-/tmp/rest-app-routes-port-${port}.log}"

set -a
. /tmp/nudge-server.env
set +a

export NODE_PORT="$port"
export SERVER_URL="http://127.0.0.1:${port}"
export FRONTEND_URL="http://localhost:${port}"
export NUDGE_APP_URL="http://127.0.0.1:${port}"

exec "$bin" >"$log" 2>&1
