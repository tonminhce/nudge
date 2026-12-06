#!/bin/sh
# Boot a lane-local port for the PR block against the already-seeded parity database.
#
# Two sibling lanes (meta-converge on 3077, field-renderers on 3076) are booted against the same
# nudge_ui_parity right now, so this script never drops or recreates it: AGENTS.md says a lane points
# at its own port, not its own database. Everything it needs is exported into /tmp/pr-lane/port.env so a
# second shell can pick the server up without retyping the secret-bearing URL.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../../.." && pwd)
LANE_PORT=${LANE_PORT:-3074}
BIN=/tmp/nudge-target-permissions-parity/debug/nudge-server
OUT=/tmp/pr-lane
mkdir -p "$OUT"

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$LANE_PORT/metadata"; then
  echo "PORT_BUSY=$LANE_PORT"
  exit 1
fi

. "$WORKTREE/rust/tools/pg-shared.sh"

PG_DATABASE_URL=$(nudge_pg_url nudge_ui_parity)
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE=1"; exit 3; }
export PG_DATABASE_URL REDIS_URL

secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) ;;
  '') echo "ENV_APP_SECRET_MISMATCH=no /tmp env file signed nudge_ui_parity"; exit 3 ;;
  *)
    APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
    [ -n "$APP_SECRET" ] || { echo "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
    export APP_SECRET
    ;;
esac

core_tables=$(nudge_psql nudge_ui_parity -tAc \
  "select count(*) from information_schema.tables where table_schema='core';" 2>/dev/null | tr -d '[:space:]')
echo "CORE_TABLES=${core_tables:-0} REDIS=$REDIS_URL PORT=$LANE_PORT"
[ "${core_tables:-0}" -gt 0 ] || { echo "DB_EMPTY=nudge_ui_parity has no core schema"; exit 3; }

export NODE_PORT=$LANE_PORT
export SERVER_URL="http://127.0.0.1:$LANE_PORT"
export FRONTEND_URL="http://localhost:$LANE_PORT"
export NUDGE_FRONTEND_DIST="$WORKTREE/rust/crates/front-app/dist"
export SKIP_MIGRATIONS=true

"$BIN" > "$OUT/port-$LANE_PORT.log" 2>&1 &
PORT_PID=$!
echo "$PORT_PID" > "$OUT/port.pid"

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$LANE_PORT/metadata"; then
    owners=$(lsof -nP -iTCP:"$LANE_PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $PORT_PID "*) ready=1 ;;
      *) echo "OWNER_MISMATCH expected=$PORT_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { echo "PORT_READY=0 see $OUT/port-$LANE_PORT.log"; tail -12 "$OUT/port-$LANE_PORT.log"; exit 1; }
echo "PORT_PID=$PORT_PID PORT_READY=1"

nudge_ledger_creds > /dev/null || true
CREDS_FILE="${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"
python3 "$WORKTREE/rust/tools/mint-port-token.py" "http://127.0.0.1:$LANE_PORT" "$OUT/port-token.json" \
  > "$OUT/mint-port.log" 2>&1 || { echo "PORT_TOKEN_MINT_RC=$? "; tail -6 "$OUT/mint-port.log"; exit 1; }
python3 "$WORKTREE/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$OUT/ref-token.json" \
  > "$OUT/mint-ref.log" 2>&1 || { echo "REF_TOKEN_MINT_RC=$?"; tail -6 "$OUT/mint-ref.log"; exit 1; }
echo "PORT_TOKEN=1 REF_TOKEN=1 CREDS=$CREDS_FILE"

python3 - "$LANE_PORT" "$OUT" <<'PY'
import json, sys, urllib.request

port, out = sys.argv[1], sys.argv[2]


def ask(url, path, query, token, origin):
    body = json.dumps({"query": query}).encode()
    head = {"Content-Type": "application/json", "Origin": origin,
            "Authorization": "Bearer " + token["token"]}
    if token.get("origin"):
        from urllib.parse import urlsplit
        head["Host"] = urlsplit(token["origin"]).netloc
    req = urllib.request.Request(url + path, data=body, headers=head, method="POST")
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.loads(resp.read().decode("utf8", "replace"))


# `objects` is a paginated connection, so a bare `{ objects { id } }` answers GRAPHQL_VALIDATION_FAILED on
# both planes: a probe written that way reports a live token as dead. The edges shape is what the nesting
# capture itself resolves ids through.
COUNTABLE = 'query{ objects(paging: {first: 200}){ edges{ node{ id namePlural } } } }'
ref = json.load(open(out + "/ref-token.json"))
p = json.load(open(out + "/port-token.json"))
r = ask("http://127.0.0.1:3001", "/metadata", COUNTABLE, ref, "http://127.0.0.1:3001")
n = len((((r.get("data") or {}).get("objects") or {}).get("edges")) or [])
q = ask("http://127.0.0.1:" + port, "/metadata", COUNTABLE, p, "http://127.0.0.1:" + port)
m = len((((q.get("data") or {}).get("objects") or {}).get("edges")) or [])
print("REF_PROBE_OBJECTS=%d PORT_PROBE_OBJECTS=%d" % (n, m))
print("REF_PROBE_OK=1" if n > 0 else "REF_PROBE_OK=0 (dead token: the read is empty)")
PY
