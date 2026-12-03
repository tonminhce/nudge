#!/usr/bin/env bash
# Start this lane's nudge-server on its own port against the shared parity database.
#
#   LANE_PORT=3022 bash rust/parity/error-transport/run-port-server.sh
#
# Reads APP_SECRET and the connection URLs from /tmp/nudge-server.env and never
# prints them. The binary comes from the lane's own target dir so the main gate's
# rust/target stays untouched. NUDGE_FRONTEND_DIST is forced to this worktree's
# bundle (the env file points it at the main checkout, which would make the
# browser legs test main's wasm instead of this lane's); set
# FRONTEND_DIST_OVERRIDE to serve another bundle.
set -euo pipefail

lane_root="$(cd "$(dirname "$0")/../../.." && pwd)"
env_file="${ENV_FILE:-/tmp/nudge-server.env}"
port="${LANE_PORT:-3022}"
target_dir="${CARGO_TARGET_DIR:-/tmp/nudge-target-error-code-transport}"
log="${LANE_LOG:-/tmp/et-port-${port}.log}"

if [ ! -x "${target_dir}/debug/nudge-server" ]; then
  echo "no nudge-server in ${target_dir}/debug" >&2
  exit 1
fi

set -a
# shellcheck disable=SC1090
source "${env_file}"
set +a

export NODE_PORT="${port}"
export PORT="${port}"
export SERVER_URL="http://127.0.0.1:${port}"
export FRONTEND_URL="http://127.0.0.1:${port}"
export NUDGE_FRONTEND_DIST="${FRONTEND_DIST_OVERRIDE:-${lane_root}/rust/crates/front-app/dist}"
export REDIS_URL="${REDIS_URL:-redis://127.0.0.1:6380}"
export TEST_METADATA_REDIS_URL="${TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}"
export SKIP_MIGRATIONS="${SKIP_MIGRATIONS:-true}"

echo "starting port server on ${port} (log ${log})"
exec "${target_dir}/debug/nudge-server" >"${log}" 2>&1
