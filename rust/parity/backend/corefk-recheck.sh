#!/bin/sh
# Re-measure the API surface against this lane's build served on :3100 with the Trunk bundle.
# The bundle matters: without NUDGE_FRONTEND_DIST every app-shell path answers as a missing
# route, which inflates the differ's rest leg by ~55 rows on the same build.
set -eu
cd "$(git rev-parse --show-toplevel)"

PORT_ORIGIN="${PORT_ORIGIN:-http://127.0.0.1:3100}"
REF_TOKEN_FILE="${REF_TOKEN_FILE:-/tmp/corefk-ref-token.json}"
PORT_TOKEN_FILE="${PORT_TOKEN_FILE:-/tmp/corefk-port3100.json}"

python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json "$REF_TOKEN_FILE" >/dev/null
python3 rust/tools/mint-port-token.py "$PORT_ORIGIN" "$PORT_TOKEN_FILE" >/dev/null
chmod 600 "$REF_TOKEN_FILE" "$PORT_TOKEN_FILE"

# REF_METADATA/REF_CORE are deliberately not set: the differ derives both the loopback URL and the
# workspace Host header from the reference token file's own origin, and passing the
# `<workspaceId>.localhost` origin through directly makes it unresolvable.
REF_TOKEN_FILE="$REF_TOKEN_FILE" \
PORT_TOKEN_FILE="$PORT_TOKEN_FILE" \
PORT_ORIGIN="$PORT_ORIGIN" \
RUN_DATE="${RUN_DATE:-$(date +%Y-%m-%d)}" \
  python3 rust/tools/api-surface-diff.py
