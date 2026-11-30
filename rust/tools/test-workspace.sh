#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

container="${NUDGE_TEST_DATABASE_CONTAINER:-infra-db-1}"
database_name="nudge_workspace_test_$$"
metadata_redis_url="${TEST_METADATA_REDIS_URL:-${NUDGE_TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}}"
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

docker exec "$container" createdb -U postgres "$database_name"
printf 'Running workspace tests against isolated database %s\n' "$database_name"
TEST_METADATA_REDIS_URL="$metadata_redis_url" \
  NUDGE_TEST_DATABASE_URL="$database_url" cargo test --workspace -- --test-threads=1
