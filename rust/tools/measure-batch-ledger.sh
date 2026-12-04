#!/bin/sh
# Re-measure the API-surface ledger against a freshly built, freshly seeded port instance.
#
# The count in rust/UI_PARITY.md is only worth what the binary underneath it is worth: a stale
# nudge-server answering the seed and the measure is what produced the 85 phantom rows in the
# batch U pre-merge run. So this runner builds, proves freshness from the linker's own dependency
# list, owns both ports, and stamps an rc marker for every leg into its log. Read the markers, not
# the exit code of the wrapper.
#
# The generated ledger block lands in rust/parity/backend/api-surface-diff-$RUN_LABEL-ui-parity-block.md
# and is spliced into rust/UI_PARITY.md by hand; a run never rewrites the shared copy unless
# SYNC_UI_PARITY=1 is set while no other lane is editing it.
set -u

WORKTREE=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
BIN=$WORKTREE/rust/target/debug/nudge-server
DEPINFO=$WORKTREE/rust/target/debug/nudge-server.d
DIST=$WORKTREE/rust/crates/front-app/dist
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
SEED_PORT=${SEED_PORT:-3027}
MEAS_PORT=${MEAS_PORT:-3021}
# The workspace the fixture seeds is taken from the parity token when one exists: re-provisioning the
# parity database through sign-up yields a new id, and a stale literal here made a run die as SEED_RC=1
# with no explanation of why. NUDGE_MEASURE_WS still wins.
TOKEN_WS=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json")).get("workspaceId") or "")' 2>/dev/null)
WS=${NUDGE_MEASURE_WS:-${TOKEN_WS:-}}
DB=${NUDGE_MEASURE_DB:-nudge_ui_parity}
# shellcheck source=/dev/null
. "$(dirname "$0")/pg-shared.sh"
RUN_LABEL=${RUN_LABEL:-$(date -u +%Y-%m-%d)-$(git -C "$WORKTREE" rev-parse --short HEAD)-seeded}
LOG=${LOG:-/tmp/measure-ledger-$(date -u +%H%M%S).log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "TIP=$(git -C "$WORKTREE" rev-parse --short HEAD)"
say "RUN_LABEL=$RUN_LABEL SEED_PORT=$SEED_PORT MEAS_PORT=$MEAS_PORT"

for tool in cargo curl python3 lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
[ -d "$DIST" ] || say "DIST_MISSING=$DIST (the REST leg needs the app-shell dist)"

if [ "${SKIP_BUILD:-0}" = 1 ]; then
  say "BUILD_SKIPPED=1"
else
  ( cd "$WORKTREE/rust" && cargo build -j 2 -p nudge-server ) >> "$LOG" 2>&1
  say "BUILD_RC=$?"
fi
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }

stale=""
stale_count=0
if [ -r "$DEPINFO" ]; then
  srcs=$(sed 's/^[^:]*: //' "$DEPINFO" | tr -d '\n' | tr '\\' ' ' | tr -s ' ' '\n')
  dep_count=$(printf '%s\n' "$srcs" | grep -c '\.rs$')
  for src in $srcs; do
    case "$src" in *.rs) ;; *) continue ;; esac
    if [ -f "$src" ] && [ "$src" -nt "$BIN" ]; then
      stale="$stale $src"
      stale_count=$((stale_count + 1))
    fi
  done
  say "GUARD=depinfo sources=$dep_count newer_than_bin=$stale_count"
else
  stale=$(find "$WORKTREE/rust/crates/server" "$WORKTREE/rust/crates/core" -name '*.rs' -newer "$BIN" 2>/dev/null)
  say "GUARD=fallback-scan"
fi
if [ -n "$stale" ]; then
  say "BIN_STALE=1$stale"
  exit 1
fi
say "BIN_FRESH=1"

for port in "$SEED_PORT" "$MEAS_PORT"; do
  if lsof -nP -iTCP:"$port" -sTCP:LISTEN -t >/dev/null 2>&1; then
    say "PORT_BUSY=$port pid=$(lsof -nP -iTCP:$port -sTCP:LISTEN -t | tr '\n' ' ')"
    exit 1
  fi
done

set -a
. "$ENV_FILE"
set +a
# The differ mints its own expired port token, and it can only sign one the instance accepts if it reads
# the same file this script booted the server from. Name it instead of letting the child fall back to a
# hardcoded path: the fingerprint-matched secret is usually a different /tmp file.
export NUDGE_SERVER_ENV="$ENV_FILE"

# The env file is a hand-written /tmp artifact and it drifts: it carried PG_DATABASE_URL for the Homebrew
# server on :5444, which holds no parity database at all, so the seed server died with
# `database "nudge_ui_parity" does not exist` while BUILD_RC and BIN_FRESH both read green. AGENTS.md fixes
# one Postgres, so the measurement target is derived from the shared source of truth instead of inherited;
# REDIS_URL gets the same treatment because the file's port had no listener either.
env_pg_before="$PG_DATABASE_URL"
env_redis_before="$REDIS_URL"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then
  export PG_DATABASE_URL REDIS_URL
else
  say "REDIS_UNREACHABLE=no redis answered for $env_redis_before or 127.0.0.1:6379"
  exit 3
fi
say "ENV_PG_REWRITTEN=$(printf '%s' "$env_pg_before" | sed -E 's#://[^@]*@#://***@#') -> $(printf '%s' "$PG_DATABASE_URL" | sed -E 's#://[^@]*@#://***@#')"
say "ENV_REDIS_REWRITTEN=$env_redis_before -> $REDIS_URL"
# A server booted with a secret other than the one that provisioned this database cannot decrypt its
# own signing key, so /auth/sign-up answers 500 and the fixture silently has no workspace to seed.
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) say "ENV_APP_SECRET=matches the key id core.signingKey expects" ;;
  '') say "ENV_APP_SECRET_MISMATCH=no /tmp env file carries an APP_SECRET whose fingerprint matches $DB's signing key: sign-up will 500 with 'no encryption key matches the envelope key id'. Boot with the secret that provisioned the database. Not a code verdict."
      exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { say "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET
     export NUDGE_SERVER_ENV="$secret_env"
     say "ENV_APP_SECRET_ADOPTED=$secret_env (that secret signed $DB's signing key)" ;;
esac

tables=""
if command -v psql >/dev/null 2>&1; then
  tables=$(psql "$PG_DATABASE_URL" -tAc \
    "select count(*) from information_schema.tables where table_schema='core';" 2>/dev/null | tr -d '[:space:]')
fi
say "SEED_DB_CORE_TABLES=${tables:-unknown}"
if [ "${tables:-0}" = "0" ]; then
  say "SEED_DB_EMPTY=$DB exists but has no core schema: run nudge_pg_recreate $DB then the fixture, do not measure"
  exit 3
fi
# What the fixture needs is a workspace row carrying a databaseSchema. A pinned id that no longer
# exists (the parity token outlived a database recreate) surfaces as `no workspace schema yet` inside
# the fixture, which reads as a tooling bug — so fall back to the fixture's own sign-up provisioning
# path and adopt the workspace id it just minted.
ws_schema=""
if command -v psql >/dev/null 2>&1; then
  ws_schema=$(psql "$PG_DATABASE_URL" -tAc \
    "select coalesce(\"databaseSchema\",'NO_SCHEMA') from core.workspace where id::text = '$WS';" 2>/dev/null | tr -d '[:space:]')
fi
say "SEED_WS=$WS ws_schema=${ws_schema:-ABSENT}"
if [ -z "$ws_schema" ] || [ "$ws_schema" = "NO_SCHEMA" ]; then
  say "SEED_WS_UNSEEDED=$WS -> provisioning through the fixture sign-up path instead of pinning"
  PIN_WS=""
else
  PIN_WS="$WS"
fi

# One identity end to end: the fixture signs in with the creds file, and the workspace it seeds is the
# pinned id. If those name different workspaces the metadata API rejects the fixture's relation create
# (the target object is not visible to that token) and SEED_RC=1 looks like a product regression.
# Called without a command substitution: the function exports the variable, and a `$(...)` capture would
# set it only in the subshell, leaving the fixture signed in as the default parity email while the pin
# names another workspace.
nudge_ledger_creds > /dev/null || true
CREDS_FILE="${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"
say "SEED_CREDS=$CREDS_FILE"
creds_email=$(nudge_creds_email "$CREDS_FILE" | tr -d "'\"\\\\;")
own_ws=""
if [ -n "$creds_email" ] && command -v psql >/dev/null 2>&1; then
  own_ws=$(nudge_psql "$DB" -tAc \
    "select uw.\"workspaceId\" from core.\"userWorkspace\" uw join core.user u on u.id = uw.\"userId\"
     where u.email = '$creds_email' and uw.\"deletedAt\" is null order by uw.\"createdAt\" limit 1;" \
    2>/dev/null | tr -d '[:space:]')
fi
say "SEED_CREDS_EMAIL=$creds_email own_ws=${own_ws:-NO_MEMBERSHIP}"
if [ -n "$PIN_WS" ] && [ -n "$own_ws" ] && [ "$own_ws" != "$PIN_WS" ]; then
  say "SEED_IDENTITY_SPLIT=the creds email belongs to $own_ws while the pin is $PIN_WS: the fixture would seed a workspace its token cannot see. Not a code verdict."
  exit 3
fi

SEED_LOG="/tmp/measure-ledger-seed-$$.log"
NODE_PORT="$SEED_PORT" \
SERVER_URL="http://127.0.0.1:$SEED_PORT" \
FRONTEND_URL="http://localhost:$SEED_PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SEED_LOG" 2>&1 &
SEED_PID=$!
say "SEED_BIND=node_port=$SEED_PORT env_node_port=$(grep -oE '^NODE_PORT=.*' "$ENV_FILE" | tail -1)"
trap 'kill "$SEED_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$SEED_PORT/metadata"; then
    owners=$(lsof -nP -iTCP:"$SEED_PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SEED_PID "*) ready=1 ;;
      *) say "SEED_OWNER_MISMATCH expected=$SEED_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { say "SEED_READY=0"; tail -12 "$SEED_LOG" >> "$LOG"; exit 1; }
say "SEED_READY=1 SEED_PID=$SEED_PID SEED_PORT=$SEED_PORT"

NUDGE_PORT_ORIGIN="http://localhost:$SEED_PORT" \
  python3 "$WORKTREE/rust/tools/seed-parity-fixture.py" "$DB" "$PIN_WS" \
  > "/tmp/measure-ledger-seedscript-$$.log" 2>&1
SEED_RC=$?
tail -20 "/tmp/measure-ledger-seedscript-$$.log" >> "$LOG"
say "SEED_RC=$SEED_RC PIN_WS=${PIN_WS:-UNPINNED}"
if [ "$SEED_RC" != 0 ]; then
  say "SEED_FAILED=rc=$SEED_RC: the fixture did not seed, so any ledger block from this run measures an empty workspace. Not a code verdict."
  exit 1
fi
# When the fixture took the sign-up path it created a new workspace, so the id the probe legs and the
# differ must use is the one in the token file it just rewrote, not the stale literal.
if [ -z "$PIN_WS" ]; then
  NEW_WS=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json")).get("workspaceId") or "")' 2>/dev/null)
  if [ -n "$NEW_WS" ] && [ "$NEW_WS" != "$WS" ]; then
    say "SEED_WS_ADOPTED=$NEW_WS (was $WS)"
    WS="$NEW_WS"
  else
    say "SEED_WS_HELD=$WS"
  fi
fi
if command -v psql >/dev/null 2>&1; then
  PSQL=psql
elif [ -x /opt/homebrew/opt/postgresql@17/bin/psql ]; then
  PSQL=/opt/homebrew/opt/postgresql@17/bin/psql
else
  PSQL=""
fi
if [ -n "$PSQL" ]; then
  say "TARGET_PROBE_TYPES=$(nudge_psql "$DB" -tAc \
    "select type, count(*) from core.\"fieldMetadata\" where name=\$\$targetProbe\$\$ group by type;" | tr '\n' ';')"
fi

# The probe identity must be the reference's identity: the live reference's Admin role carries
# canAccessAllTools=false (read-only measurement on :3001) and the port's product default is false
# too (the DDL default and auth/service.rs both say false). A parity workspace whose Admin was
# promoted by a test fixture keeps canAccessAllTools=true, which hands the tool-bucket flag to the
# probe and makes the port answer 400 where the reference answers 403. Re-assert the product default
# for the probe's own workspace so the measurement compares like with like.
if [ -n "$PSQL" ]; then
  PROBE_ROLE_RESET=$(nudge_psql "$DB" -tAc "update core.role set \"canAccessAllTools\" = false where \"workspaceId\" = '$WS' and label = 'Admin';" 2>&1)
  say "PROBE_IDENTITY_ADMIN_TOOL_FLAG_RESET=$PROBE_ROLE_RESET"
  PROBE_ROLE_STATE=$(nudge_psql "$DB" -tAc "select label || ':' || \"canAccessAllTools\" from core.role where \"workspaceId\" = '$WS' order by label;" | tr '\n' ';')
  say "PROBE_IDENTITY_ROLES=$PROBE_ROLE_STATE"
fi

kill "$SEED_PID" 2>/dev/null || true
wait "$SEED_PID" 2>/dev/null || true
SEED_STOPPED_RC=$?
say "SEED_STOPPED=1 (wait rc=$SEED_STOPPED_RC)"
sleep 3

cd "$WORKTREE" || { say "WORKTREE_CD_FAILED=1"; exit 1; }
SYNC_UI_PARITY=${SYNC_UI_PARITY:-0} NUDGE_PORT=$MEAS_PORT RUN_LABEL=$RUN_LABEL \
  sh rust/tools/differ-fidelity-run.sh >> "$LOG" 2>&1
say "MEASURE_RC=$?"
say "SEEDED_MEASURE_DONE=1"
say "END=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
