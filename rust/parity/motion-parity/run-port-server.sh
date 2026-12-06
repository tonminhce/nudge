#!/usr/bin/env bash
# Start this lane's nudge-server on its own port against the shared parity database.
#
#   LANE_PORT=3055 bash rust/parity/motion-parity/run-port-server.sh
#
# Serves THIS worktree's freshly built frontend bundle, so the motion capture measures
# this lane's transition rules and not the main checkout's.
set -euo pipefail

lane_root="$(cd "$(dirname "$0")/../../.." && pwd)"
env_file="${ENV_FILE:-/tmp/nudge-server.env}"
port="${LANE_PORT:-3055}"
target_dir="${CARGO_TARGET_DIR:-/tmp/nudge-target-motion-parity}"
log="${LANE_LOG:-/tmp/mo-port-${port}.log}"

if [ ! -x "${target_dir}/debug/nudge-server" ]; then
  echo "no nudge-server in ${target_dir}/debug" >&2
  exit 1
fi

set -a
# shellcheck disable=SC1090
source "${env_file}"
set +a

# The shared env file names the Homebrew Postgres on :5444 and a Redis on :6380, neither of which
# is this repository's infrastructure (see AGENTS.md). Point at the one Postgres and the one shared
# Redis instead, and keep the parity database.
export PG_DATABASE_URL="${PG_DATABASE_URL_OVERRIDE:-postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity}"
export REDIS_URL="${REDIS_URL_OVERRIDE:-redis://127.0.0.1:6379}"
export TEST_METADATA_REDIS_URL="${TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6379/15}"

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
