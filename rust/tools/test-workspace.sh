#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

container="${NUDGE_TEST_DATABASE_CONTAINER:-infra-db-1}"
database_name="nudge_workspace_test_$$"
metadata_redis_url="${TEST_METADATA_REDIS_URL:-${NUDGE_TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}}"
redis_container="${NUDGE_TEST_REDIS_CONTAINER:-nudge-test-redis-$$}"
redis_image="${NUDGE_TEST_REDIS_IMAGE:-redis:7}"
redis_url="${TEST_REDIS_URL:-}"
created_redis_container=""
database_url="$(
  python3 - "$database_name" "${NUDGE_TEST_BASE_DATABASE_URL:-}" <<'PY'
import pathlib
import re
import sys
from urllib.parse import urlsplit, urlunsplit

source = pathlib.Path("tools/run-same-db-server.py").read_text()
patterns = (
    r'NUDGE_PG_DATABASE_URL",\s*"([^"]+)"',
    r'"PG_DATABASE_URL":\s*"([^"]+)"',
    r'PG_DATABASE_URL[^\n]*?"(postgres(?:ql)?://[^"]+)"',
)
url = sys.argv[2] or next(
    (match.group(1) for pattern in patterns if (match := re.search(pattern, source))),
    None,
)
if url is None:
    raise SystemExit("reference database url not found in tools/run-same-db-server.py")
parts = urlsplit(url)
print(urlunsplit((parts.scheme, parts.netloc, "/" + sys.argv[1], "", "")))
PY
)"

cleanup_redis() {
  if [ -n "$created_redis_container" ]; then
    docker rm --force "$created_redis_container" >/dev/null 2>&1 || true
  fi
}
trap cleanup_redis EXIT

if [ -z "$redis_url" ]; then
  redis_port="$(
    python3 - <<'PY'
import socket

with socket.socket() as probe:
    probe.bind(("127.0.0.1", 0))
    print(probe.getsockname()[1])
PY
)"
  docker run --detach --name "$redis_container" \
    --publish "127.0.0.1:${redis_port}:6379" "$redis_image" >/dev/null
  created_redis_container="$redis_container"
  for _ in $(seq 1 30); do
    if docker exec "$redis_container" redis-cli ping 2>/dev/null | grep -q PONG; then
      break
    fi
    sleep 1
  done
  docker exec "$redis_container" redis-cli ping | grep -q PONG
  redis_url="redis://127.0.0.1:${redis_port}"
fi

docker exec "$container" createdb -U postgres "$database_name"
printf 'Running workspace tests against isolated database %s and isolated Redis %s\n' "$database_name" "$redis_url"
TEST_METADATA_REDIS_URL="$metadata_redis_url" \
  TEST_REDIS_URL="$redis_url" \
  NUDGE_TEST_DATABASE_URL="$database_url" cargo test --workspace -- --test-threads=1
