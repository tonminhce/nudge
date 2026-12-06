#!/usr/bin/env bash
# Recreate + seed nudge_ui_parity the way rust/tools/measure-batch-ledger.sh does (same helpers, same
# env-derived overrides), then leave a server listening on the lane's own port for measurement.
set -u
export PATH="$PATH:/opt/homebrew/bin:/usr/local/bin:/opt/homebrew/opt/postgresql@17/bin"
REPO=/Users/tonminh-mac/Documents/GitHub/nudge
BIN=/tmp/nudge-target-coverage-census/debug/nudge-server
PORT=${CC_PORT:-3079}
OUT=/tmp/cc-bm12
DB=nudge_ui_parity
ENV_FILE=/tmp/nudge-server.env
mkdir -p "$OUT"

command -v psql >/dev/null 2>&1 || { echo "PSQL=missing"; exit 3; }
# shellcheck disable=SC1091
source "$REPO/rust/tools/pg-shared.sh"

set -a
# shellcheck disable=SC1091
. "$ENV_FILE"
set +a
export NUDGE_SERVER_ENV="$ENV_FILE"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS=none-live"; exit 3; }
export PG_DATABASE_URL REDIS_URL
echo "ENV_PG=$PG_DATABASE_URL"
echo "ENV_REDIS=$REDIS_URL"

echo "PRE_SIGNINGKEY_ROWS=$(psql "$PG_DATABASE_URL" -tAc "select count(*) from core.\"signingKey\"" 2>/dev/null || echo query-failed)"
nudge_pg_recreate "$DB" || { echo "RECREATE=failed"; exit 3; }
echo "RECREATE=ok"

# Boot with the env file's APP_SECRET so the signing key this database gets is the one the tracked
# instrument's default env file carries (fingerprint c4bba86f).
APP_SECRET=$(nudge_env_value "$ENV_FILE" APP_SECRET)
export APP_SECRET
export NODE_PORT="$PORT"
export HOST=127.0.0.1
export SKIP_MIGRATIONS=false
export NUDGE_FRONTEND_DIST="$REPO/rust/crates/front-app/dist"
export RUST_LOG=warn
"$BIN" > "$OUT/server.log" 2>&1 &
SRV=$!
echo "SERVER_PID=$SRV"
ready=no
for _ in $(seq 1 45); do
  curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$PORT/metadata" && { ready=yes; break; }
  sleep 1
done
echo "PORT_LISTEN=$ready"
[ "$ready" = yes ] || { tail -15 "$OUT/server.log"; kill "$SRV" 2>/dev/null; exit 4; }
owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')
echo "PORT_OWNERS=[$owners] expect=$SRV"

nudge_ledger_creds > /dev/null || true
CREDS="${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"
echo "SEED_CREDS=$CREDS email=$(nudge_creds_email "$CREDS")"
NUDGE_PORT_ORIGIN="http://localhost:$PORT" \
  python3 "$REPO/rust/tools/seed-parity-fixture.py" "$DB" "" > "$OUT/seed.log" 2>&1
echo "SEED_RC=$?"
tail -6 "$OUT/seed.log"
echo "POST_SIGNINGKEY_ROWS=$(psql "$PG_DATABASE_URL" -tAc "select count(*) from core.\"signingKey\"" 2>/dev/null)"
echo "ACTIVE_KEY_ID=$(psql "$PG_DATABASE_URL" -tAc "select split_part(\"privateKey\",':',3) from core.\"signingKey\" where \"isCurrent\"=true and \"revokedAt\" is null limit 1" 2>/dev/null)"
echo "WS_COUNT=$(psql "$PG_DATABASE_URL" -tAc "select count(*) from core.workspace" 2>/dev/null)"
echo "TOKEN_FILE_WS=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json")).get("workspaceId"))' 2>/dev/null)"
echo "$SRV" > "$OUT/server.pid"
