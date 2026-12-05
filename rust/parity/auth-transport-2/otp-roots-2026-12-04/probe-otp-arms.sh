#!/bin/sh
# Decide, at query time, whether each metadata OTP carrier has a dispatch ARM or only a declared
# shape. Anonymous requests prove the shape exists (argument errors) but not the arm, so this sends
# WELL-FORMED documents with bogus values plus a real parity bearer token.
#
# Discriminator (read from the product code, then confirmed live): the authenticated dispatcher's
# fallthrough at metadata/api/handlers.rs:269 and the public one at :1462 both answer
#   Cannot query field "X" on type.            <-- note: empty type name
# while the parse stage answers
#   Cannot query field "X" on type "Mutation". <-- with the type name
# A business error (INVALID_OTP, user not found, FORBIDDEN) means an arm ran.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
DIR=$WT/rust/parity/auth-transport-2/otp-roots-2026-12-04
PORT=3075
BASE="http://127.0.0.1:$PORT"
LOG=$DIR/probe-authenticated.txt
RAW=$DIR/raw
mkdir -p "$RAW"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url nudge_ui_parity)
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  '') echo "ENV_APP_SECRET_MISMATCH"; exit 3 ;;
  *) . "$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi

census() { # census <label>
  printf '%-26s %s\n' "$1" "$(psql "$PG_DATABASE_URL" -Atc \
    "select 'users=' || (select count(*) from core.\"user\")
       || ' ws=' || (select count(*) from core.workspace)
       || ' methods=' || (select count(*) from core.\"twoFactorAuthenticationMethod\")
       || ' appTokens=' || (select count(*) from core.\"appToken\")" 2>&1 | tail -1)"
}

set -a
NODE_PORT=$PORT SERVER_URL="http://localhost:3000" FRONTEND_URL="http://localhost:3000" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$WT/rust/target/debug/nudge-server" > "$RAW/boot.log" 2>&1 &
BOOT_PID=$!
trap 'kill $BOOT_PID 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  curl -s -o /dev/null --max-time 3 "$BASE/metadata" && { ready=1; break; }
  sleep 2
done
[ "$ready" = 1 ] || { echo "BOOT_NOT_READY"; tail -10 "$RAW/boot.log"; exit 1; }

read -r P_EMAIL P_PASSWORD P_ORIGIN <<EOF
$(python3 -c 'import json;d=json.load(open("/tmp/nudge-parity-creds.json"));print(d["email"],d["password"],d["origin"])')
EOF

{
  echo "BOOT_READY=1 PORT=$PORT seeded_identity=${P_EMAIL%%@*}"
  census 'before='
  # SignIn with the already-seeded parity identity: no provisioning, one query, and the
  # reference/port both answer the same shape. Token material is never printed.
  tok=$(curl -s --max-time 15 -X POST "$BASE/metadata" -H 'content-type: application/json' \
    -d "{\"query\":\"mutation(\$e: String!, \$p: String!) { signIn(email: \$e, password: \$p) { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }\",\"variables\":{\"e\":\"$P_EMAIL\",\"p\":\"$P_PASSWORD\"}}" \
    | python3 -c '
import json,sys
d=json.load(sys.stdin)
if d.get("errors"): print(""); raise SystemExit
t=(((d.get("data") or {}).get("signIn") or {}).get("tokens")) or {}
a=(t.get("accessOrWorkspaceAgnosticToken") or {}).get("token")
print(a or "")')
  echo "PORT_TOKEN_len=${#tok} signed_in=$([ -n "$tok" ] && echo yes || echo no)"
} > "$LOG" 2>&1

md() { # md <document> — authenticated metadata post, answer summary only
  body=$(printf '%s' "$1" | python3 -c 'import json,sys; print(json.dumps({"query": sys.stdin.read()}))')
  if [ -n "$tok" ]; then
    out=$(curl -s --max-time 15 -H 'content-type: application/json' -H "authorization: Bearer $tok" \
      -d "$body" "$BASE/metadata")
  else
    out=$(curl -s --max-time 15 -H 'content-type: application/json' -d "$body" "$BASE/metadata")
  fi
  printf '%-72s %s\n' "$(printf '%s' "$1" | tr -d '\n' | cut -c1-72)" "$(printf '%s' "$out" | python3 -c '
import json,sys
raw=sys.stdin.read().strip()
try: d=json.loads(raw)
except Exception: print("UNPARSEABLE len=%d" % len(raw)); raise SystemExit
if d.get("errors"):
    e=d["errors"][0]; ext=e.get("extensions") or {}
    print("error=%s subCode=%s msg=%s" % (ext.get("code"), ext.get("subCode"), e.get("message")))
else:
    print("DATA %s" % json.dumps(d.get("data"))[:80])')"
}

{
  echo '--- the nine OTP carriers, well-formed args, bogus values, parity bearer ---'
  md 'mutation { initiateOTPProvisioningForAuthenticatedUser { uri } }'
  md 'mutation { initiateOTPProvisioning(loginToken: "bogus", origin: "http://localhost:3000") { uri } }'
  md 'mutation { verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000") { success } }'
  md 'mutation { getAuthTokensFromOTP(otp: "000000", loginToken: "bogus", origin: "http://localhost:3000") { tokens { accessOrWorkspaceAgnosticToken { token } } } }'
  md 'mutation { getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode: "bogus", loginToken: "bogus", origin: "http://localhost:3000") { isTwoFactorAuthenticationReset } }'
  md 'mutation { generateTwoFactorAuthenticationBackupCodes { backupCodes } }'
  md 'query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }'
  md 'mutation { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: "00000000-0000-0000-0000-000000000000") { success } }'
  md 'mutation { generateTwoFactorAuthenticationRecoveryCode(userId: "00000000-0000-0000-0000-000000000000") { recoveryCode expiresAt } }'
  echo '--- controls on the same boot and token ---'
  md 'query { currentUser { id email } }'
  md 'query { currentWorkspace { id } }'
  md 'mutation { definitelyNotARoot261 { uri } }'
  md 'query { twoFactorAuthenticationRecoveryStatus(userId: "00000000-0000-0000-0000-000000000000") { isAwaitingRecoveryEnrollment } }'
  census 'after='
  echo 'PROBE_DONE'
} >> "$LOG" 2>&1

kill $BOOT_PID 2>/dev/null || true
wait $BOOT_PID 2>/dev/null || true
rm -f "$RAW"/boot.log
echo "BOOT_STOPPED=1"
cat "$LOG"
