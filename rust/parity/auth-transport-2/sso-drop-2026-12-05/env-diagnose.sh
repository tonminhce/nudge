#!/bin/sh
# Decide whether the filtered e2e run's failures are my tree or the ad-hoc boot: hit the two legs that
# went red (REST sign-up, and the carrier SSO redeem) against a server booted from THIS tree and print
# only status + error envelope, never a token.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/env-diagnose-2026-12-05.log
BIN=/tmp/nudge-target-auth-transport/debug/nudge-server
PORT=3043
BOOT_LOG=/tmp/auth-transport-3043-diag.boot.log
export PATH="/opt/homebrew/bin:$PATH"
: > "$LOG"
say() { printf '%s\n' "$*" | tee -a "$LOG"; }

redact() {
  python3 -c "
import json,sys
raw=sys.stdin.read()
try:
    d=json.loads(raw)
except Exception:
    print('non-json head=%r' % raw[:160]); raise SystemExit
def scrub(o):
    if isinstance(o,dict): return {k:scrub(v) for k,v in o.items()}
    if isinstance(o,list): return [scrub(v) for v in o]
    if isinstance(o,str) and len(o)>48: return '<len %d>' % len(o)
    return o
print(json.dumps(scrub(d),sort_keys=True)[:600])
"
}

say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD) port=$PORT"
: > "$BOOT_LOG"
( set -a; . /tmp/nudge-server-ui-parity.env; set +a
  export NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" NUDGE_FRONTEND_DIST="$WT/front-app/dist" SKIP_MIGRATIONS=true
  exec "$BIN" ) >> "$BOOT_LOG" 2>&1 &
BOOT_PID=$!
say "BOOT_PID=$BOOT_PID"

i=0
while [ $i -lt 40 ]; do
  code=$(curl -s -o /dev/null -w '%{http_code}' -m 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
  [ "$code" = "200" ] && break
  i=$((i + 1)); sleep 2
done
say "HEALTHZ=$code after ${i} probes"

SUF="$(date +%s)"
say "--- leg A: POST /auth/sign-up (the leg that answered 500) ---"
RESP=$(curl -s -w $'\n%{http_code}' -m 60 -X POST "http://127.0.0.1:$PORT/auth/sign-up" \
  -H 'content-type: application/json' \
  -d "{\"email\":\"diag-$SUF@nudge.test\",\"password\":\"SuperSecret123\",\"workspaceDisplayName\":\"Diag HQ\",\"subdomain\":\"nudge-diag-$SUF\"}")
STATUS="${RESP##*$'\n'}"
BODY="${RESP%$'\n'*}"
say "  sign_up_status=$STATUS"
printf '%s' "$BODY" | redact | sed 's/^/  body /' | tee -a "$LOG"

say "--- leg B: the carrier SSO redeem (the leg whose no-error assert failed) ---"
TOKEN=$(openssl rand -hex 32)
HASH=$(printf '%s' "$TOKEN" | shasum -a 256 | cut -d' ' -f1)
USER_ID=$(uuidgen)
PSQL="psql -tA postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity"
$PSQL -c "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\") VALUES ('$USER_ID', 'diag-sso-$USER_ID@nudge.test', true)" >> "$LOG" 2>&1
$PSQL -c "INSERT INTO core.\"appToken\" (\"userId\", type, value, \"expiresAt\", context) VALUES ('$USER_ID', 'SSO_EXCHANGE_TOKEN', '$HASH', now() + interval '5 minutes', '{\"authProvider\":\"google\"}')" >> "$LOG" 2>&1
say "  seeded_user=$USER_ID"
R=$(curl -s -m 30 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' \
  -d "{\"query\":\"mutation(\$ssoExchangeToken: String!) { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: \$ssoExchangeToken) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }\",\"variables\":{\"ssoExchangeToken\":\"$TOKEN\"}}")
printf '%s' "$R" | redact | sed 's/^/  carrier /' | tee -a "$LOG"
say "  tokens_present=$(printf '%s' "$R" | grep -c '"token":"')"

$PSQL -c "DELETE FROM core.\"appToken\" WHERE \"userId\" = '$USER_ID'" >> "$LOG" 2>&1
$PSQL -c "DELETE FROM core.\"user\" WHERE id = '$USER_ID'" >> "$LOG" 2>&1
say "  probe_user_rows_left=$(psql -tA 'postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity' -c "SELECT count(*) FROM core.\"user\" WHERE id = '$USER_ID'")"

say "--- server-side errors around these legs ---"
grep -aiE "ERROR|WARN|panic" "$BOOT_LOG" | tail -8 | sed 's/^/   BOOT /' | tee -a "$LOG"
kill "$BOOT_PID" 2>/dev/null
say "KILLED_BOOT_PID=$BOOT_PID"
say "RUN_DONE=$(date -u +%FT%TZ)"
