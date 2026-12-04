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
WS=${NUDGE_MEASURE_WS:-225e7928-607e-438c-b6c2-950a7b675206}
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
  python3 "$WORKTREE/rust/tools/seed-parity-fixture.py" "$DB" "$WS" \
  > "/tmp/measure-ledger-seedscript-$$.log" 2>&1
SEED_RC=$?
tail -20 "/tmp/measure-ledger-seedscript-$$.log" >> "$LOG"
say "SEED_RC=$SEED_RC"
if command -v psql >/dev/null 2>&1; then
  PSQL=psql
elif [ -x /opt/homebrew/opt/postgresql@17/bin/psql ]; then
  PSQL=/opt/homebrew/opt/postgresql@17/bin/psql
else
  PSQL=""
fi
if [ -n "$PSQL" ]; then
  say "TARGET_PROBE_TYPES=$("$PSQL" -h 127.0.0.1 -p "$nudge_pg_port" -U "$nudge_pg_user" -d "$DB" -tAc \
    "select type, count(*) from core.\"fieldMetadata\" where name=\$\$targetProbe\$\$ group by type;" | tr '\n' ';')"
fi

# The probe identity must be the reference's identity: the live reference's Admin role carries
# canAccessAllTools=false (read-only measurement on :3001) and the port's product default is false
# too (the DDL default and auth/service.rs both say false). A parity workspace whose Admin was
# promoted by a test fixture keeps canAccessAllTools=true, which hands the tool-bucket flag to the
# probe and makes the port answer 400 where the reference answers 403. Re-assert the product default
# for the probe's own workspace so the measurement compares like with like.
if [ -n "$PSQL" ]; then
  PROBE_ROLE_RESET=$("$PSQL" -h 127.0.0.1 -p "$nudge_pg_port" -U "$nudge_pg_user" -d "$DB" -tAc "update core.role set \"canAccessAllTools\" = false where \"workspaceId\" = '$WS' and label = 'Admin';" 2>&1)
  say "PROBE_IDENTITY_ADMIN_TOOL_FLAG_RESET=$PROBE_ROLE_RESET"
  PROBE_ROLE_STATE=$("$PSQL" -h 127.0.0.1 -p "$nudge_pg_port" -U "$nudge_pg_user" -d "$DB" -tAc "select label || ':' || \"canAccessAllTools\" from core.role where \"workspaceId\" = '$WS' order by label;" | tr '\n' ';')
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
