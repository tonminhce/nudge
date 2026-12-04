#!/bin/sh
# Prove, at query time, whether the nine metadata OTP carriers are dispatched or armless.
# Reads the port's own answer for each root on /metadata (anonymous) plus two controls, then
# checks the core plane. No valid payload is sent, so no row can be written on any plane.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
DIR=$WT/rust/parity/auth-transport-2/otp-roots-2026-12-04
PORT=3075
BASE="http://127.0.0.1:$PORT"
LOG=$DIR/probe.txt
mkdir -p "$DIR"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url nudge_ui_parity)
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  '') echo "ENV_APP_SECRET_MISMATCH=no env file signs nudge_ui_parity"; exit 3 ;;
  CURRENT) APP_SECRET=${APP_SECRET:-} ;;
  *) . "$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi

set -a
NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$WT/rust/target/debug/nudge-server" > "$DIR/boot.log" 2>&1 &
BOOT_PID=$!
trap 'kill $BOOT_PID 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  if curl -s -o /dev/null --max-time 3 "$BASE/metadata"; then ready=1; break; fi
  sleep 2
done
[ "$ready" = 1 ] || { echo "BOOT_NOT_READY"; tail -8 "$DIR/boot.log"; exit 1; }
echo "BOOT_READY=1 PORT=$PORT" > "$LOG"

probe() { # probe <plane> <document>
  body=$(printf '%s' "$2" | python3 -c 'import json,sys; print(json.dumps({"query": sys.stdin.read()}))')
  out=$(curl -s --max-time 10 -w '\nHTTP=%{http_code}' -H 'content-type: application/json' \
    -d "$body" "$BASE/$1")
  code=$(printf '%s' "$out" | tail -1 | cut -d= -f2)
  text=$(printf '%s' "$out" | sed '$d' | python3 -c '
import json,sys
raw = sys.stdin.read().strip()
try:
    d = json.loads(raw)
except Exception:
    print("UNPARSEABLE len=%d" % len(raw)); raise SystemExit
if "errors" in d and d.get("errors"):
    e = d["errors"][0]
    ext = e.get("extensions") or {}
    print("error=%s subCode=%s msg=%s" % (ext.get("code"), ext.get("subCode"), e.get("message")))
else:
    print("data=%s" % json.dumps(d.get("data"))[:90])
')
  printf '%-9s %-64s %s  %s\n' "$1" "$(printf '%s' "$2" | tr -d '\n' | cut -c1-64)" "http=$code" "$text" >> "$LOG"
}

echo '--- the nine OTP roots, metadata plane, anonymous ---' >> "$LOG"
for root in initiateOTPProvisioning initiateOTPProvisioningForAuthenticatedUser \
            verifyTwoFactorAuthenticationMethodForAuthenticatedUser getAuthTokensFromOTP \
            getAuthTokensFromTwoFactorAuthenticationRecoveryCode \
            generateTwoFactorAuthenticationBackupCodes twoFactorAuthenticationBackupCodeStatus \
            deleteTwoFactorAuthenticationMethod generateTwoFactorAuthenticationRecoveryCode; do
  probe metadata "mutation { $root { __typename } }"
done

echo '--- same names as queries (the reference declares mutations; a query answer is also a refusal) ---' >> "$LOG"
for root in initiateOTPProvisioning twoFactorAuthenticationBackupCodeStatus; do
  probe metadata "query { $root { __typename } }"
done

echo '--- controls ---' >> "$LOG"
probe metadata 'mutation { renewToken(refreshToken: "x") { accessToken } }'
probe metadata 'mutation { getAuthTokensFromLoginToken(loginToken: "x", origin: "http://localhost") { accessToken } }'
probe metadata 'mutation { definitelyNotARoot261 { __typename } }'
probe metadata 'query { currentUser { id } }'
probe graphql  'mutation { initiateOTPProvisioning { __typename } }'
probe graphql  'mutation { signIn(email: "a@b.c", password: "x") { tokens { accessToken } } }'

echo '--- row census on the parity db (must be unchanged by an anonymous probe) ---' >> "$LOG"
psql "$PG_DATABASE_URL" -Atc \
  'select concat('"'two_factor_method_rows='"', count(*)) from core."twoFactorAuthenticationMethod"' \
  >> "$LOG" 2>&1
echo "PROBE_DONE" | tee -a "$LOG"
kill $BOOT_PID 2>/dev/null || true
wait $BOOT_PID 2>/dev/null || true
echo "BOOT_STOPPED=1"
