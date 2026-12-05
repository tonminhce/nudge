#!/bin/sh
# Validate the rewritten SSO carrier legs against a server built from THIS tree, on the lane's own
# port, against the lane-writable parity database. The redeem-success leg is the one the reference
# cannot be asked for (minting an exchange token there means writing core."appToken"), so this script
# is the port-side witness for it; the refusal frames are compared to the reference by
# sso-carrier-frame.py. Seeded rows are removed at the end so the parity DB is left as found.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/carrier-live-2026-12-05.log
BIN=/tmp/nudge-target-auth-transport/debug/nudge-server
PORT=3043
DB=nudge_ui_parity
PSQL="psql -tA postgres://postgres:postgres@127.0.0.1:5432/$DB"
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
: > "$LOG"

say() { printf '%s\n' "$*" | tee -a "$LOG"; }

export PATH="/opt/homebrew/bin:$PATH"
command -v psql cargo >/dev/null || { say "ENV_MISSING psql or cargo absent from PATH"; exit 4; }
say "PSQL=$(command -v psql) CARGO=$(command -v cargo)"
say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD) port=$PORT db=$DB"

# core."signingKey" is an enc:v2 envelope keyed by whichever APP_SECRET first booted against this
# database, so the booting secret must be the one that provisioned it or every token-minting leg
# answers "no encryption key matches the envelope key id". Same discovery the ledger instrument uses.
. "$WT/rust/tools/pg-shared.sh"
ADOPTED_APP_SECRET=""
if secret_env=$(nudge_app_secret_env "postgres://postgres:postgres@127.0.0.1:5432/$DB"); then
  case "$secret_env" in
    CURRENT) say "APP_SECRET_ENV=CURRENT" ;;
    *) ADOPTED_APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
       say "APP_SECRET_ENV_ADOPTED=${secret_env##*/} adopted_len=${#ADOPTED_APP_SECRET}" ;;
  esac
else
  say "APP_SECRET_ENV_UNRESOLVED=no /tmp env secret decrypts $DB core.signingKey"
fi

if [ ! -x "$BIN" ]; then
  say "BUILD_MISSING building the lane binary (low footprint, -j 1)"
  (cd "$WT/rust" && cargo build -j 1 -p nudge-server --bin nudge-server >> "$LOG" 2>&1) \
    || { say "BUILD_RC=$? abort"; exit 2; }
fi
say "BIN_MTIME=$(stat -f %Sm -t %FT%T "$BIN")"

BOOT_LOG=/tmp/auth-transport-3043.boot.log
: > "$BOOT_LOG"
( set -a; . /tmp/nudge-server-ui-parity.env
  if [ -n "$ADOPTED_APP_SECRET" ]; then APP_SECRET="$ADOPTED_APP_SECRET"; fi
  set +a
  export NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" NUDGE_FRONTEND_DIST="$WT/front-app/dist" SKIP_MIGRATIONS=true
  "$BIN" >> "$BOOT_LOG" 2>&1 ) &
BOOT_PID=$!
say "BOOT_PID=$BOOT_PID"

READY=0
i=0
while [ $i -lt 60 ]; do
  code=$(curl -s -o /dev/null -w '%{http_code}' -m 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
  if [ "$code" = "200" ]; then READY=1; break; fi
  i=$((i + 1))
  sleep 2
done
say "HEALTHZ=$READY after ${i} probes"
if [ "$READY" -ne 1 ]; then
  say "ABORT server never answered /healthz"
  tail -12 "$BOOT_LOG" | sed 's/^/   BOOT /' | tee -a "$LOG"
  kill "$BOOT_PID" 2>/dev/null
  exit 3
fi

TOKEN=$(openssl rand -hex 32)
HASH=$(printf '%s' "$TOKEN" | shasum -a 256 | cut -d' ' -f1)
USER_ID=$(uuidgen)
EMAIL="sso-drop-probe-${USER_ID}@nudge.test"
$PSQL -c "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\") VALUES ('$USER_ID', '$EMAIL', true)" >> "$LOG" 2>&1
$PSQL -c "INSERT INTO core.\"appToken\" (\"userId\", type, value, \"expiresAt\", context) VALUES ('$USER_ID', 'SSO_EXCHANGE_TOKEN', '$HASH', now() + interval '5 minutes', '{\"authProvider\":\"google\"}')" >> "$LOG" 2>&1
say "SEEDED user=$USER_ID token_hash_prefix=${HASH:0:8}"

Q() {
  printf '{"query":"mutation($ssoExchangeToken: String!) { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: $ssoExchangeToken) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }","variables":{"ssoExchangeToken":"%s"}}' "$1"
}

RED=/tmp/nudge-target-auth-transport-redact.py
cat > "$RED" <<'PY'
import re, sys
text = sys.stdin.read()
text = re.sub(r'("token":")[^"]{8,}', r'\1<REDACTED>', text)
text = re.sub(r'eyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]{4,}', '<REDACTED_JWT>', text)
sys.stdout.write(text)
PY
redact() { python3 "$RED"; }

say "--- leg 1: redeem a minted exchange token"
R1=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' -d "$(Q "$TOKEN")")
printf '%s\n' "$R1" | redact | head -c 400 >> "$LOG"
say "  access_token_present=$(printf '%s' "$R1" | grep -c '"accessOrWorkspaceAgnosticToken":{"token":"')"
say "  refresh_token_present=$(printf '%s' "$R1" | grep -c '"refreshToken":{"token":"')"
say "  carried_no_error=$(printf '%s' "$R1" | grep -c '"errors"')"
A_TOKEN=$(printf '%s' "$R1" | grep -o '"accessOrWorkspaceAgnosticToken":{"token":"[^"]*"' | head -1 | cut -d'"' -f6)
R_TOKEN=$(printf '%s' "$R1" | grep -o '"refreshToken":{"token":"[^"]*"' | head -1 | cut -d'"' -f6)
say "  agnostic_len=${#A_TOKEN} refresh_len=${#R_TOKEN}"

say "--- leg 2: the same token a second time (single use)"
R2=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' -d "$(Q "$TOKEN")")
say "  code=$(printf '%s' "$R2" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4) subCode=$(printf '%s' "$R2" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4)"
say "  message=$(printf '%s' "$R2" | grep -o '"message":"[^"]*"' | head -1 | cut -d'"' -f4)"

say "--- leg 3: an unknown 64-char token"
R3=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' -d "$(Q "$(printf 'a%.0s' $(seq 1 64))")")
say "  code=$(printf '%s' "$R3" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4) subCode=$(printf '%s' "$R3" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4)"

say "--- leg 4: the missing argument (the REST handler's 400 INVALID_INPUT counterpart)"
R4=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' \
  -d '{"query":"mutation { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: \"\") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"}')
say "  code=$(printf '%s' "$R4" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4) subCode=$(printf '%s' "$R4" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4)"
say "  message=$(printf '%s' "$R4" | grep -o '"message":"[^"]*"' | head -1 | cut -d'"' -f4)"

say "--- leg 5: does the credential from leg 1 still work? renewToken on the metadata plane"
R5=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H 'content-type: application/json' \
  -d "{\"query\":\"mutation(\$appToken: String!) { renewToken(appToken: \$appToken) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }\",\"variables\":{\"appToken\":\"$R_TOKEN\"}}")
say "  renewed_refresh_present=$(printf '%s' "$R5" | grep -c '"refreshToken":{"token":"')"
CU=$(curl -s -m 20 -X POST "http://127.0.0.1:$PORT/metadata" -H "authorization: Bearer $A_TOKEN" -H 'content-type: application/json' \
  -d '{"query":"query { currentUser { id email } }"}')
say "  currentUser code=$(printf '%s' "$CU" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4) subCode=$(printf '%s' "$CU" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4)"

say "--- the two-sided wire frame capture (reference + this server)"
python3 "$D/sso-carrier-frame.py" "$PORT" >> "$LOG" 2>&1
say "CAPTURE_RC=$?"
python3 "$D/sso-carrier-frame.py" "$PORT" > "$D/sso-carrier-frame-2026-12-05.txt" 2>&1

$PSQL -c "DELETE FROM core.\"appToken\" WHERE \"userId\" = '$USER_ID'" >> "$LOG" 2>&1
$PSQL -c "DELETE FROM core.\"user\" WHERE id = '$USER_ID'" >> "$LOG" 2>&1
say "CLEANUP remaining_probe_rows=$($PSQL -c "SELECT count(*) FROM core.\"user\" WHERE email = '$EMAIL'")"

kill "$BOOT_PID" 2>/dev/null
say "KILLED_BOOT_PID=$BOOT_PID"
say "RUN_DONE=$(date -u +%FT%TZ)"
