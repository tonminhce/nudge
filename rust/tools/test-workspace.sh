#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

# shellcheck source=/dev/null
. "$(dirname "$0")/pg-shared.sh"
container="$nudge_pg_container"
database_name="$nudge_harness_db"
metadata_redis_url="${TEST_METADATA_REDIS_URL:-${NUDGE_TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}}"
redis_container="nudge_test_redis_$$"
base_url="$nudge_pg_base_url"
redis_pid=""
metadata_redis_pid=""
app_pid=""
lock_watch_pid=""

cleanup() {
  docker rm --force "$redis_container" >/dev/null 2>&1 || true
  docker rm --force "${metadata_redis_container:-}" >/dev/null 2>&1 || true
  [ -n "$lock_watch_pid" ] && kill "$lock_watch_pid" >/dev/null 2>&1 || true
  [ -n "$app_pid" ] && kill "$app_pid" >/dev/null 2>&1 || true
  [ -n "$redis_pid" ] && kill "$redis_pid" >/dev/null 2>&1 || true
  [ -n "$metadata_redis_pid" ] && kill "$metadata_redis_pid" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# The shared harness database is recreated in place, never named after this process id, so a run
# leaves exactly one database behind instead of another numbered copy. The call below waits for the
# port 3040 mutex so an overlapping run cannot reset a database another harness is using.
acquire_shared_database() {
  nudge_pg_recreate "$database_name"
  database_url="$(nudge_pg_url "$database_name")"
  if ! psql "$database_url" -tAc 'select 1' >/dev/null 2>&1; then
    printf 'The shared database %s is not reachable at %s\n' "$database_name" "$database_url" >&2
    exit 1
  fi
}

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

# The docker VM can keep a stale allocation for 6380 with no host listener answering, so the
# metadata redis walks a candidate list instead of failing the whole gate on one pinned port.
metadata_redis_port=""
for candidate in 6380 $(seq 6401 6419); do
  if port_is_open "$candidate"; then
    redis-cli -p "$candidate" ping 2>/dev/null | grep -q PONG || continue
    metadata_redis_port="$candidate"
    printf 'Reusing the metadata redis already answering on %s\n' "$candidate"
    break
  fi
  if [ "$use_docker_redis" = "1" ]; then
    docker run --detach --rm --name "$metadata_redis_container" \
      --publish "127.0.0.1:${candidate}:6379" redis:7 >/dev/null 2>&1 || continue
  else
    redis-server --port "$candidate" --save '' --appendonly no >/dev/null 2>&1 &
    metadata_redis_pid=$!
  fi
  if wait_for_redis "$candidate"; then
    metadata_redis_port="$candidate"
    break
  fi
done
if [ -z "$metadata_redis_port" ]; then
  printf 'No candidate port could serve the metadata redis (tried 6380 and 6401-6419)\n' >&2
  exit 1
fi
metadata_redis_url="redis://127.0.0.1:${metadata_redis_port}/15"

printf "Running workspace tests against the shared database %s on %s:%s (recreated by the next run), redis %s and metadata redis %s\n" \
  "$database_name" "$nudge_pg_host" "$nudge_pg_port" "$redis_port" "$metadata_redis_url"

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

acquire_shared_database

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
  # The leg prints one line per test, so a quiet leg is a blocked leg. This watcher prints the
# waiter/holder pairs of the harness database while cargo test runs; a green run prints nothing
# at all, and a stalled run leaves the blocked query, its holder, and the holder's last query in
# the same log the verdict is read from.
lock_wait_watch() {
  local db_url="$1" cargo_pid="$2"

  (
    while kill -0 "$cargo_pid" 2>/dev/null; do
      sleep "${NUDGE_HARNESS_LOCK_WATCH_INTERVAL:-20}"
      psql "$db_url" -X -tA -F'|' <<'SQL' 2>/dev/null | grep -v '^[[:space:]]*$' | sed 's/^/HARNESS_LOCK_WAIT| /' || true
SELECT w.pid,
       coalesce((now() - w.query_start)::interval(0)::text, '?'),
       left(regexp_replace(w.query, '\s+', ' ', 'g'), 140),
       b.pid,
       b.state,
       coalesce((now() - b.query_start)::interval(0)::text, '?'),
       left(regexp_replace(b.query, '\s+', ' ', 'g'), 140)
FROM pg_stat_activity w
CROSS JOIN LATERAL unnest(pg_blocking_pids(w.pid)) AS holder(pid)
JOIN pg_stat_activity b ON b.pid = holder.pid
WHERE w.datname = current_database()
SQL
    done
  ) &
  lock_watch_pid=$!
}

cargo test --workspace -- --test-threads=1 &
cargo_pid=$!
lock_wait_watch "$database_url" "$cargo_pid"
harness_rc=0
wait "$cargo_pid" || harness_rc=$?
kill "$lock_watch_pid" 2>/dev/null || true
exit "$harness_rc"
