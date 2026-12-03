#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

container="${NUDGE_TEST_DATABASE_CONTAINER:-infra-db-1}"
database_name="nudge_workspace_test_$$"
metadata_redis_url="${TEST_METADATA_REDIS_URL:-${NUDGE_TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}}"
redis_container="nudge_test_redis_$$"
base_url="${NUDGE_TEST_BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5444/postgres}"
redis_pid=""
metadata_redis_pid=""
app_pid=""

cleanup() {
  docker rm --force "$redis_container" >/dev/null 2>&1 || true
  docker rm --force "${metadata_redis_container:-}" >/dev/null 2>&1 || true
  [ -n "$app_pid" ] && kill "$app_pid" >/dev/null 2>&1 || true
  [ -n "$redis_pid" ] && kill "$redis_pid" >/dev/null 2>&1 || true
  [ -n "$metadata_redis_pid" ] && kill "$metadata_redis_pid" >/dev/null 2>&1 || true
}
trap cleanup EXIT

database_url="$(
  python3 - "$database_name" "$base_url" <<'PY'
import sys
from urllib.parse import urlsplit, urlunsplit

parts = urlsplit(sys.argv[2])
print(urlunsplit((parts.scheme, parts.netloc, "/" + sys.argv[1], "", "")))
PY
)"

if createdb --maintenance-db="$base_url" "$database_name" 2>/dev/null; then
  :
elif docker ps -a --format '{{.Names}}' 2>/dev/null | grep -qx "$container"; then
  docker exec "$container" createdb -U postgres "$database_name"
else
  printf 'Could not create the isolated database %s against %s\n' "$database_name" "$base_url" >&2
  exit 1
fi

if ! psql "$database_url" -tAc 'select 1' >/dev/null 2>&1; then
  printf 'The isolated database %s is not reachable at the URL the server will use\n' "$database_name" >&2
  exit 1
fi

port_is_open() {
  python3 - "$1" <<'PY'
import socket
import sys

with socket.socket() as probe:
    probe.settimeout(0.3)
    sys.exit(0 if probe.connect_ex(("127.0.0.1", int(sys.argv[1]))) == 0 else 1)
PY
}

wait_for_redis() {
  for _ in $(seq 1 60); do
    if redis-cli -p "$1" ping 2>/dev/null | grep -q PONG; then
      return 0
    fi
    sleep 1
  done
  return 1
}

start_local_redis() {
  if port_is_open "$1"; then
    redis-cli -p "$1" ping 2>/dev/null | grep -q PONG && return 0 || return 1
  fi
  REDIS_PORT="$1"
  redis-server --port "$1" --save '' --appendonly no >/dev/null 2>&1 &
  REDIS_PID=$!
  if ! wait_for_redis "$1"; then
    printf 'Local redis on port %s did not answer PING\n' "$1" >&2
    exit 1
  fi
}

redis_port=""
metadata_redis_container="nudge_test_redis_meta_$$"
use_docker_redis=0

harness_redis_port() {
  for candidate in 6379 $(seq 6385 6399); do
    if ! port_is_open "$candidate"; then
      printf '%s' "$candidate"
      return 0
    fi
  done
  printf 'No free port for the isolated harness redis\n' >&2
  exit 1
}

if docker info >/dev/null 2>&1 && docker image inspect redis:7 >/dev/null 2>&1; then
  use_docker_redis=1
  redis_port="$(harness_redis_port)"
  docker run --detach --rm --name "$redis_container" --publish "127.0.0.1:${redis_port}:6379" redis:7 >/dev/null
  if ! wait_for_redis "$redis_port"; then
    printf 'The isolated redis on port %s did not answer PING\n' "$redis_port" >&2
    exit 1
  fi
else
  redis_port="$(harness_redis_port)"
  start_local_redis "$redis_port"
  redis_pid="$REDIS_PID"
fi

if ! port_is_open 6380; then
  if [ "$use_docker_redis" = "1" ]; then
    docker run --detach --rm --name "$metadata_redis_container" --publish 127.0.0.1:6380:6379 redis:7 >/dev/null
  else
    redis-server --port 6380 --save '' --appendonly no >/dev/null 2>&1 &
    metadata_redis_pid=$!
  fi
  if ! wait_for_redis 6380; then
    printf 'The metadata redis on port 6380 did not answer PING\n' >&2
    exit 1
  fi
  metadata_redis_url="redis://127.0.0.1:6380/15"
fi

printf "Running workspace tests against isolated database %s (retained after the run), isolated redis %s and metadata redis %s\n" \
  "$database_name" "$redis_port" "$metadata_redis_url"

# The workspace resolution used by the auth round trip asks the workspace's own server, so the
# server has to run against the same isolated database on the port the fixture declares.
cargo build -j 2 -p nudge-server
if [ -f "${NUDGE_SERVER_ENV_FILE:-/tmp/nudge-server.env}" ]; then
  set -a
  . "${NUDGE_SERVER_ENV_FILE:-/tmp/nudge-server.env}"
  set +a
fi

wait_for_port_free() {
  for _ in $(seq 1 "${NUDGE_HARNESS_PORT_WAIT_STEPS:-120}"); do
    if ! port_is_open "$1"; then
      return 0
    fi
    sleep 30
  done
  return 1
}

if ! wait_for_port_free 3040; then
  printf 'Another harness run still owns port 3040; refusing to test against a server this run did not start\n' >&2
  exit 1
fi

server_log="${NUDGE_HARNESS_SERVER_LOG:-/tmp/nudge-harness-server.log}"
# The server installs its own webhook delivery workers, so it has to keep its own redis database:
# sharing the tests' database 0 lets those workers claim and finish the queue entries the webhook
# fixtures drive themselves.
server_redis_url="redis://127.0.0.1:${redis_port}/1"
NODE_PORT=3040 \
  SERVER_URL=http://127.0.0.1:3040 \
  FRONTEND_URL=http://127.0.0.1:3040 \
  PG_DATABASE_URL="$database_url" \
  REDIS_URL="$server_redis_url" \
  SKIP_MIGRATIONS=true \
  ./target/debug/nudge-server >"$server_log" 2>&1 &
app_pid=$!
for _ in $(seq 1 90); do
  if ! kill -0 "$app_pid" 2>/dev/null; then
    printf 'The workspace server on port 3040 exited before it answered, see %s\n' "$server_log" >&2
    exit 1
  fi
  if port_is_open 3040; then
    break
  fi
  sleep 1
done
if ! port_is_open 3040; then
  printf 'The workspace server on port 3040 did not start, see %s\n' "$server_log" >&2
  exit 1
fi

TEST_METADATA_REDIS_URL="$metadata_redis_url" \
  TEST_REDIS_URL="redis://127.0.0.1:${redis_port}" \
  NUDGE_REQUIRE_REDIS_TESTS=1 \
  NUDGE_TEST_DATABASE_URL="$database_url" \
  cargo test --workspace -- --test-threads=1
