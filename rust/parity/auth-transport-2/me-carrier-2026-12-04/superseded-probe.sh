#!/bin/sh
# Reproduce the "old session superseded" scenario against the rebuilt lane binary and dump, for the
# superseded cookie, the metadata currentUser answer, the REST data-plane answer, and the DB row.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
BIN=$WT/rust/target/debug/nudge-server
PORT=3073
BASE="http://127.0.0.1:$PORT"
OUT=/tmp/sup-probe
mkdir -p "$OUT"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
DB=nudge_ui_parity
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  '') echo "ENV_APP_SECRET_MISMATCH"; exit 3 ;;
  *) . "$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi
set -a
NODE_PORT=$PORT SERVER_URL="http://localhost:3000" FRONTEND_URL="http://localhost:3000" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$BIN" > "$OUT/boot.log" 2>&1 &
BOOT_PID=$!
trap 'kill "$BOOT_PID" 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  curl -s -o /dev/null --max-time 3 "$BASE/metadata" && { ready=1; break; }
  sleep 2
done
echo "BOOT_READY=$ready"
[ "$ready" = 1 ] || { tail -12 "$OUT/boot.log"; exit 1; }

SFX="$(date +%H%M%S)"
EMAIL="sup-$SFX@nudge.test"
PASSWORD="SuperSecret123"
HDRS="$OUT/hdrs.txt"
OPT_IN="x-twenty-session-cookie: 1"

# 1. sign up with the session-cookie opt-in
curl -s -D "$HDRS" -o "$OUT/signup.json" -X POST "$BASE/auth/sign-up" \
  -H 'content-type: application/json' -H "$OPT_IN" -H "origin: $BASE" \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\",\"workspaceDisplayName\":\"Sup HQ\",\"subdomain\":\"sup-$SFX\"}"
COOKIE_A="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
echo "COOKIE_A_len=${#COOKIE_A}"

meta() { curl -s --max-time 15 -X POST "$BASE/metadata" -H 'content-type: application/json' "$@"; }

# 2. the fresh cookie serves identity
meta -H "cookie: twenty-session=$COOKIE_A" -H "$OPT_IN" -H "origin: $BASE" \
  -d '{"query":"query { currentUser { id email currentWorkspace { id } } }"}' > "$OUT/a-first.json"
WS_ID="$(python3 -c 'import json,sys;d=json.load(open(sys.argv[1]));print(((d.get("data") or {}).get("currentUser") or {}).get("currentWorkspace",{}).get("id",""))' "$OUT/a-first.json")"
echo "WS_ID_present=${#WS_ID}"
head -c 200 "$OUT/a-first.json"; printf '\n'

# 3. a second login-token exchange revokes the first session
LT="$(curl -s --max-time 15 -X POST "$BASE/auth/login-token" -H 'content-type: application/json' \
  -H "$OPT_IN" -H "origin: $BASE" -H "cookie: twenty-session=$COOKIE_A" \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\",\"workspaceId\":\"$WS_ID\"}" \
  | python3 -c 'import json,sys;print((json.load(sys.stdin) or {}).get("loginToken",""))')"
echo "LOGIN_TOKEN_len=${#LT}"
curl -s -D "$OUT/hdrs2.txt" -o "$OUT/tokens.json" -X POST "$BASE/auth/tokens" \
  -H 'content-type: application/json' -H "$OPT_IN" -H "origin: $BASE" -H "cookie: twenty-session=$COOKIE_A" \
  -d "{\"loginToken\":\"$LT\",\"workspaceId\":\"$WS_ID\"}"
COOKIE_B="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$OUT/hdrs2.txt" | head -1 | cut -d= -f2)"
echo "COOKIE_B_len=${#COOKIE_B} differs=$([ "$COOKIE_B" != "$COOKIE_A" ] && echo 1 || echo 0)"

# 4. the superseded cookie, three ways
meta -H "cookie: twenty-session=$COOKIE_A" -H "$OPT_IN" -H "origin: $BASE" \
  -d '{"query":"query { currentUser { id email currentWorkspace { id } } }"}' > "$OUT/a-after.json"
echo "--- metadata currentUser with SUPERSEDED cookie ---"; head -c 400 "$OUT/a-after.json"; printf '\n'
echo -n "GET /rest/people (data plane) -> "
curl -s -o "$OUT/rest-after.json" -w 'http %{http_code} ' --max-time 15 \
  -H "cookie: twenty-session=$COOKIE_A" -H "$OPT_IN" -H "origin: $BASE" "$BASE/rest/people"
head -c 200 "$OUT/rest-after.json"; printf '\n'
meta -H "cookie: twenty-session=$COOKIE_B" -H "$OPT_IN" -H "origin: $BASE" \
  -d '{"query":"query { currentUser { id email } }"}' > "$OUT/b-after.json"
echo "--- metadata currentUser with NEW cookie ---"; head -c 200 "$OUT/b-after.json"; printf '\n'

# 5. the DB rows
psql "$PG_DATABASE_URL" -tAc \
  "SELECT s.id, s.\"tokenHash\", (s.\"revokedAt\" IS NOT NULL) AS revoked, s.\"revokedReason\"
     FROM core.\"userSession\" s JOIN core.\"user\" u ON u.id = s.\"userId\"
    WHERE u.email = '$EMAIL' ORDER BY s.\"createdAt\"" > "$OUT/sessions.txt" 2>&1
sed 's/[0-9a-f]\{20,\}/<hash>/' "$OUT/sessions.txt"
echo "PROBE_DONE"
kill "$BOOT_PID" 2>/dev/null || true
