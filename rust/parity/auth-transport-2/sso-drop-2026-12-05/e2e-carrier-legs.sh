#!/bin/sh
# Boot THIS tree's binary on the lane's own port against the lane-writable parity database and run the
# two e2e sections the drop moved onto the metadata plane (sso, two-factor). Nothing here touches the
# gate's mutex port 3040 or nudge_workspace_test; the parity database is the one lanes may write, and the
# suites' rows are created under new workspace subdomains rather than mutating existing ones.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/e2e-carrier-legs-2026-12-05.log
BIN=/tmp/nudge-target-auth-transport/debug/nudge-server
# The battery is written for a server on 127.0.0.1:3000: its cookie legs send the literal
# `origin: http://127.0.0.1:3000`, and auth/session.rs:587 accepts an origin only when it equals the
# request's own base origin or appears in the allow-list. Run it on any other port and those legs answer
# 403 before reaching the code under test — that is boot configuration, not behaviour. CI (ci.yml:154-168)
# boots exactly this way: SERVER_URL=http://localhost:3000, NODE_ENV=development, then bash tools/auth-e2e.sh
# with BASE defaulting to 127.0.0.1:3000. Port 3040 stays untouched (the gate's mutex), and the lane's own
# carrier witness keeps 3043.
PORT=3000
BOOT_LOG=/tmp/auth-transport-3000.boot.log
RUN=/tmp/auth-e2e-carrier-only
export PATH="/opt/homebrew/bin:$PATH"
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
: > "$LOG"
say() { printf '%s\n' "$*" | tee -a "$LOG"; }

command -v psql curl uuidgen >/dev/null || { say "ENV_MISSING host tool absent from PATH"; exit 4; }
[ -x "$BIN" ] || { say "BUILD_MISSING no lane binary"; exit 5; }
say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD) port=$PORT"
say "BIN_MTIME=$(stat -f %Sm -t %FT%T "$BIN")"

mkdir -p "$RUN/e2e"
cp "$WT/rust/tools/auth-e2e.sh" "$RUN/auth-e2e.sh"
ln -sf "$WT/rust/tools/e2e/sso.inc.sh" "$RUN/e2e/sso.inc.sh"
ln -sf "$WT/rust/tools/e2e/two-factor.inc.sh" "$RUN/e2e/two-factor.inc.sh"
say "FILTERED_SECTIONS=$(ls -1 "$RUN/e2e" | tr '\n' ' ')"

: > "$BOOT_LOG"
# core."signingKey" is keyed by whichever APP_SECRET first booted against nudge_ui_parity, so the boot
# must adopt that secret or every token-minting leg answers "no encryption key matches the envelope key
# id". Same discovery the ledger instrument uses; the env value is never printed.
. "$WT/rust/tools/pg-shared.sh"
ADOPTED_APP_SECRET=""
if secret_env=$(nudge_app_secret_env "postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity"); then
  case "$secret_env" in
    CURRENT) say "APP_SECRET_ENV=CURRENT" ;;
    *) ADOPTED_APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
       say "APP_SECRET_ENV_ADOPTED=${secret_env##*/} adopted_len=${#ADOPTED_APP_SECRET}" ;;
  esac
else
  say "APP_SECRET_ENV_UNRESOLVED=no /tmp env secret decrypts nudge_ui_parity core.signingKey"
fi
# Never take a port another process owns: resolve the listener first and stop rather than kill a peer.
if listener=$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t 2>/dev/null | head -1); then
  [ -n "$listener" ] && { say "PORT_BUSY=$PORT held by pid=$listener (not this lane) — refusing to boot"; exit 6; }
fi
say "PORT_FREE=$PORT"
( set -a; . /tmp/nudge-server-ui-parity.env
  if [ -n "$ADOPTED_APP_SECRET" ]; then APP_SECRET="$ADOPTED_APP_SECRET"; fi
  set +a
  export NODE_ENV=development NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" \
    NUDGE_FRONTEND_DIST="$WT/front-app/dist" SKIP_MIGRATIONS=true
  exec "$BIN" ) >> "$BOOT_LOG" 2>&1 &
BOOT_PID=$!
say "BOOT_PID=$BOOT_PID"

READY=0
i=0
while [ $i -lt 60 ]; do
  code=$(curl -s -o /dev/null -w '%{http_code}' -m 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
  [ "$code" = "200" ] && { READY=1; break; }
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

SUFFIX="$(date +%s)"
BASE="http://127.0.0.1:$PORT" SERVER_URL="http://localhost:$PORT" \
  E2E_DATABASE_URL="postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity" \
  SUFFIX="$SUFFIX" bash "$RUN/auth-e2e.sh" > /tmp/auth-e2e-carrier-run.log 2>&1
E2E_RC=$?
say "E2E_RC=$E2E_RC"
grep -E "^\[|checks, .* failures" /tmp/auth-e2e-carrier-run.log | tail -8 | sed 's/^/   SECTION /' | tee -a "$LOG"
grep -c "FAIL" /tmp/auth-e2e-carrier-run.log | sed 's/^/FAIL_LINES=/' | tee -a "$LOG"
grep "FAIL" /tmp/auth-e2e-carrier-run.log | head -20 | sed 's/^/   FAILED_LEG /' | tee -a "$LOG"

say "--- the two-sided wire frame capture for the three dropped routes plus the controls ---"
python3 "$D/port-vs-reference-frames.py" "$PORT" > "$D/port-vs-reference-frames-2026-12-05.txt" 2>&1
say "FRAME_CAPTURE_RC=$?"
tail -6 "$D/port-vs-reference-frames-2026-12-05.txt" | sed 's/^/   CAP /' | tee -a "$LOG"
grep -E "^(DROPPED_ROUTE_LEGS|== )" "$D/port-vs-reference-frames-2026-12-05.txt" | sed 's/^/   /' | tee -a "$LOG"

kill "$BOOT_PID" 2>/dev/null
say "KILLED_BOOT_PID=$BOOT_PID"
say "RUN_DONE=$(date -u +%FT%TZ)"
