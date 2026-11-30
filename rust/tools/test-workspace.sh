#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

container="${NUDGE_TEST_DATABASE_CONTAINER:-infra-db-1}"
database_name="nudge_workspace_test_$$"
metadata_redis_url="${TEST_METADATA_REDIS_URL:-${NUDGE_TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}}"
redis_container="nudge_test_redis_$$"
redis_image="${NUDGE_TEST_REDIS_IMAGE:-redis:7}"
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

cleanup() {
  docker exec "$container" dropdb -U postgres --if-exists "$database_name" >/dev/null
  docker rm --force "$redis_container" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker exec "$container" createdb -U postgres "$database_name"

docker run --detach --rm --name "$redis_container" --publish 127.0.0.1::6379 "$redis_image" >/dev/null
redis_port="$(docker port "$redis_container" 6379/tcp)"
redis_port="${redis_port##*:}"
for _ in $(seq 1 60); do
  if docker exec "$redis_container" redis-cli ping 2>/dev/null | grep -q PONG; then
    break
  fi
  sleep 1
done
if ! docker exec "$redis_container" redis-cli ping 2>/dev/null | grep -q PONG; then
  printf 'Redis container %s did not answer PING\n' "$redis_container" >&2
  exit 1
fi

printf 'Running workspace tests against isolated database %s, isolated redis %s and metadata redis %s\n' \
  "$database_name" "$redis_port" "$metadata_redis_url"
TEST_METADATA_REDIS_URL="$metadata_redis_url" \
  TEST_REDIS_URL="redis://127.0.0.1:${redis_port}" \
  NUDGE_REQUIRE_REDIS_TESTS=1 \
  NUDGE_TEST_DATABASE_URL="$database_url" \
  cargo test --workspace -- --test-threads=1
