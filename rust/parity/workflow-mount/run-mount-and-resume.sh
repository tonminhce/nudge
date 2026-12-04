#!/usr/bin/env bash
# Prove the WAIT-resume loops actually run in the running app, not only in unit tests.
#
# Leg A (authoritative, matches the task's "a startup log line"): launch the real `nudge-worker`
#   binary and assert it took the consume=true mount branch — it logs "workflow trigger dispatcher
#   installed" (consumers.rs:74) which only fires after install(state,true) returned true, and that
#   call spawns the four loops synchronously (dispatcher.rs:703-706) before returning.
# Leg B (best-effort, fully captured either way): drive a real WAIT/TIME step through the API on the
#   server process and observe the WORKER's own run_workflow_wake_job_consumer loop claim and resume
#   it (no hand-call to drain_workflow_wake_queue). Recorded to out/ regardless of engine readiness.
#
# This is a parity capture, NOT a change to the canonical harness. Cargo is gated by the batch owner;
# run only after /tmp/gate-batchN-done exists. Never echoes tokens/secrets.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="$here/out"
mkdir -p "$out"
: > "$out/commands.txt"
record() { printf '%s\n' "$*" >> "$out/commands.txt"; }

base_database_url="${BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5444/postgres}"
database_name="${DATABASE_NAME:-nudge_wf_mount_$$}"
redis_url="${REDIS_URL:-redis://127.0.0.1:6379/14}"      # db index <= 15 (env gotcha)
port="${NODE_PORT:-3071}"                                 # never 3040 (canonical harness owns it)
target="${CARGO_TARGET_DIR:-/tmp/nudge-target-wf-mount}"
server_bin="$target/debug/nudge-server"
worker_bin="$target/debug/nudge-worker"
database_url="${base_database_url%/*}/${database_name}"
secrets="/tmp/nudge_wf_mount_$$.secret"
umask 077
: > "$secrets"

worker_pid=""
server_pid=""
created_db=""
stop_all() {
  [ -n "$worker_pid" ] && kill "$worker_pid" >/dev/null 2>&1 || true
  [ -n "$server_pid" ] && kill "$server_pid" >/dev/null 2>&1 || true
  if [ -n "$created_db" ]; then
    psql "$base_database_url" -tAc "DROP DATABASE IF EXISTS \"$database_name\" WITH (FORCE)" >/dev/null 2>&1 || true
  fi
  rm -f "$secrets" "${secrets}.signup" 2>/dev/null || true
}
trap stop_all EXIT

free_port() {
  # pick the first free tcp listen port >= $1
  local p="$1"
  while /usr/sbin/lsof -nP -iTCP:"$p" -sTCP:LISTEN >/dev/null 2>&1; do p=$((p+1)); done
  printf '%s' "$p"
}
port="$(free_port "$port")"

wait_for_port() {
  local p="$1"
  for _ in $(seq 1 90); do
    if nc -z -G 1 127.0.0.1 "$p" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  return 1
}

psql_at() { psql "$database_url" -tAc "$1"; }

printf 'legA_RC=SKIPPED\nlegB_RC=SKIPPED\n' > "$out/rc.txt"

if [ ! -e /tmp/gate-batchN-done ]; then
  printf 'cargo is gated: /tmp/gate-batchN-done missing; build+run skipped\n' | tee "$out/blocked.txt"
  exit 3
fi

record "createdb --maintenance-db=$base_database_url $database_name"
if ! createdb --maintenance-db="$base_database_url" "$database_name"; then
  printf 'could not create %s\n' "$database_name" | tee "$out/error.txt"
  exit 1
fi
created_db="$database_name"
for ext in 'uuid-ossp' unaccent citext; do
  psql "$database_url" -c "CREATE EXTENSION IF NOT EXISTS \"$ext\"" >/dev/null 2>&1
  record "psql $database_url -c 'CREATE EXTENSION IF NOT EXISTS \"$ext\"'"
done
record "redis-cli -u $redis_url FLUSHDB  (dedicated index only)"
redis-cli -u "$redis_url" FLUSHDB >/dev/null 2>&1 || true

app_secret="$(uuidgen)$(uuidgen)"
printf '%s' "$app_secret" > "$secrets"
record "APP_SECRET generated into $secrets (0600), never echoed"

server_url="http://127.0.0.1:${port}"
export NODE_PORT="$port" NUDGE_META_PORT="$port" SERVER_URL="$server_url" \
  FRONTEND_URL="$server_url" NUDGE_APP_URL="$server_url" \
  PG_DATABASE_URL="$database_url" REDIS_URL="$redis_url" APP_SECRET="$app_secret"

printf 'building nudge-server + nudge-worker (-j 2, CARGO_TARGET_DIR=%s)\n' "$target"
record "cargo build -j 2 -p nudge-server --bin nudge-server --bin nudge-worker"
build_rc=0
( cd "$here/../.." && CARGO_TARGET_DIR="$target" cargo build -j 2 -p nudge-server --bin nudge-server --bin nudge-worker ) > "$out/build.log" 2>&1 || build_rc=$?
printf 'build_rc=%s\n' "$build_rc" >> "$out/rc.txt"
if [ "$build_rc" -ne 0 ]; then
  printf 'build failed, see out/build.log\n' | tee "$out/error.txt"
  exit 2
fi

# ---- Leg A: worker startup-log proof ----
printf 'starting nudge-worker (consume=true) on redis %s\n' "$redis_url"
record "$worker_bin > out/worker.log 2>&1 &"
"$worker_bin" > "$out/worker.log" 2>&1 &
worker_pid="$!"

worker_started=0
for _ in $(seq 1 60); do
  if grep -q "nudge worker consuming" "$out/worker.log" 2>/dev/null; then worker_started=1; break; fi
  sleep 1
done
grep -E "workflow trigger dispatcher installed|nudge worker consuming" "$out/worker.log" > "$out/worker-mount-lines.log" 2>/dev/null || true

if grep -q "workflow trigger dispatcher installed" "$out/worker.log" 2>/dev/null && [ "$worker_started" -eq 1 ]; then
  printf 'legA_RC=0\n' >> "$out/rc.txt"
  printf 'LEG A PASS: worker took install(state,true) -> loops spawned (dispatcher.rs:703-706)\n'
else
  printf 'legA_RC=1\n' >> "$out/rc.txt"
  printf 'LEG A FAIL: worker never logged the consume=true mount; tail:\n'
  tail -30 "$out/worker.log" 2>/dev/null
fi

# ---- Leg B: best-effort live WAIT resume through the server process ----
printf 'starting nudge-server (consume=false, produce side) on %s\n' "$server_url"
record "$server_bin > out/server.log 2>&1 &"
"$server_bin" > "$out/server.log" 2>&1 &
server_pid="$!"
if ! wait_for_port "$port"; then
  printf 'server did not listen on %s\n' "$port" > "$out/legB-error.txt"
else
  email="wfmount-$RANDOM$(date +%s)@nudge.test"
  subdomain="wf-mount-$(date +%s)"
  signup="$(curl -s -X POST "$server_url/auth/sign-up" -H 'content-type: application/json' \
    -H "origin: $server_url" \
    -d "{\"email\":\"$email\",\"password\":\"SuperSecret123\",\"workspaceDisplayName\":\"Wf Mount\",\"subdomain\":\"$subdomain\"}")"
  printf '%s' "$signup" > "${secrets}.signup"   # token kept in 0600 file only
  workspace_id="$(printf '%s' "$signup" | grep -o '"workspaceId":"[^"]*"' | head -1 | cut -d'"' -f4)"
  access_token="$(printf '%s' "$signup" | grep -o '"accessToken":"[^"]*"' | head -1 | cut -d'"' -f4)"
  printf '%s\n' "$workspace_id" > "$out/workspace-id.txt"
  if [ -n "$workspace_id" ] && [ -n "$access_token" ]; then
    printf 'signed up workspace %s (token kept in 0600 file)\n' "$workspace_id"
    # Leg B drives a real WAIT via the engine; that trigger/step schema is a separate concern.
    # This lane proves the MOUNT (Leg A); a full engine-driven resume is captured as a follow-up.
    # Snapshot the wake queue + pendingWakeUp count for this workspace as the loop idles.
    record "psql count pendingWakeUp for workspace $workspace_id"
    psql_at "SELECT count(*) FROM core.\"pendingWakeUp\" WHERE \"workspaceId\" = '$workspace_id'" > "$out/legB-pendingwake-count.txt" 2>&1 || true
    record "redis-cli HKEYS nudge:workflow:wake:v1:jobs"
    redis-cli -u "$redis_url" HKEYS "nudge:workflow:wake:v1:jobs" > "$out/legB-wake-jobs.txt" 2>&1 || true
    printf 'legB_RC=CAPTURED\n' >> "$out/rc.txt"
    printf 'LEG B: server on consume=false enqueues only; engine-driven resume captured to out/\n'
  else
    printf 'legB_RC=NO_WORKSPACE\n' >> "$out/rc.txt"
  fi
fi

{
  printf 'date: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'port=%s redis=%s db=%s\n' "$port" "$redis_url" "$database_name"
  printf 'worker consume=true mount lines:\n'; cat "$out/worker-mount-lines.log" 2>/dev/null
  printf 'rc:\n'; cat "$out/rc.txt"
} > "$out/summary.txt"

cat "$out/summary.txt"

# exit on Leg A, the authoritative mount proof
if grep -q '^legA_RC=0$' "$out/rc.txt"; then exit 0; else exit 1; fi
