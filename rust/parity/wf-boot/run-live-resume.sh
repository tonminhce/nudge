#!/usr/bin/env bash
# Task #242 — prove the workflow wake loops run in a booted process, not only in cargo test.
#
# Leg A: launch the real nudge-worker and require the consume=true mount line
#        (consumers.rs:74 only prints after install(state,true) returned true, and that call
#        spawns the four loops synchronously at workflow/dispatcher.rs:703-706).
# Leg B: with BOTH processes up, drive a real DELAY step end to end: a record mutation over the
#        API opens a run, the worker's run consumer executes it, the step suspends, the engine
#        itself writes core."pendingWakeUp" and queues the wake job, the worker's wake consumer
#        claims the row and queues the resume, and the run finishes. Nothing is hand-called.
#
# Cargo is gated by the batch owner: the script refuses to build until /tmp/gate-batchN-done exists.
# Never echoes a token or secret. Never touches port 3040 (the canonical harness owns it).
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="$here/out"
mkdir -p "$out"
: > "$out/commands.txt"
record() { printf '%s\n' "$*" >> "$out/commands.txt"; }

base_database_url="${BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5444/postgres}"
database_name="nudge_wf_boot_$$"
database_url="${base_database_url%/*}/${database_name}"
redis_url="${REDIS_URL:-redis://127.0.0.1:6379/13}"
target="${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR to the pinned target directory of this lane}"
server_bin="$target/debug/nudge-server"
worker_bin="$target/debug/nudge-worker"
delay_seconds="${DELAY_SECONDS:-3}"
secrets="/tmp/nudge_wf_boot_$$.secret"
umask 077
: > "$secrets"

server_pid=""
worker_pid=""
stop_all() {
  [ -n "$worker_pid" ] && kill "$worker_pid" >/dev/null 2>&1 || true
  [ -n "$server_pid" ] && kill "$server_pid" >/dev/null 2>&1 || true
  rm -f "$secrets" 2>/dev/null || true
}
trap stop_all EXIT

free_port() {
  local p="$1"
  while /usr/sbin/lsof -nP -iTCP:"$p" -sTCP:LISTEN >/dev/null 2>&1; do p=$((p + 1)); done
  printf '%s' "$p"
}

wait_for_port() {
  local p="$1"
  for _ in $(seq 1 120); do
    if nc -z -G 1 127.0.0.1 "$p" >/dev/null 2>&1; then return 0; fi
    sleep 1
  done
  return 1
}

wait_for_log() {
  local file="$1" needle="$2" steps="${3:-60}"
  for _ in $(seq 1 "$steps"); do
    if grep -q "$needle" "$file" 2>/dev/null; then return 0; fi
    sleep 1
  done
  return 1
}

q() { psql "$database_url" -tAc "$1"; }

port="$(free_port "${NODE_PORT:-3091}")"
server_url="http://127.0.0.1:${port}"
printf 'legA_RC=SKIPPED\nlegB_RC=SKIPPED\n' > "$out/rc.txt"

if [ ! -e /tmp/gate-batchN-done ] && [ "${SKIP_BUILD:-0}" != 1 ]; then
  printf 'cargo is gated: /tmp/gate-batchN-done missing, nothing was built or run\n' | tee "$out/blocked.txt"
  exit 3
fi

record "createdb --maintenance-db=<base> $database_name"
if ! createdb --maintenance-db="$base_database_url" "$database_name"; then
  printf 'could not create %s\n' "$database_name" | tee "$out/error.txt"
  exit 1
fi
for ext in 'uuid-ossp' unaccent citext; do
  psql "$database_url" -c "CREATE EXTENSION IF NOT EXISTS \"$ext\"" >/dev/null 2>&1
  record "psql $database_url -c 'CREATE EXTENSION IF NOT EXISTS \"$ext\"'"
done
record "redis-cli -u $redis_url FLUSHDB (dedicated index only)"
redis-cli -u "$redis_url" FLUSHDB >/dev/null 2>&1 || true

app_secret="$(uuidgen)$(uuidgen)"
printf '%s' "$app_secret" > "$secrets"
if [ -f "${NUDGE_SERVER_ENV_FILE:-/tmp/nudge-server.env}" ]; then
  set -a
  . "${NUDGE_SERVER_ENV_FILE:-/tmp/nudge-server.env}"
  set +a
  record "sourced ${NUDGE_SERVER_ENV_FILE:-/tmp/nudge-server.env} for the base configuration"
fi
export NODE_PORT="$port" SERVER_URL="$server_url" FRONTEND_URL="$server_url" \
  NUDGE_APP_URL="$server_url" NUDGE_META_PORT="$port" PG_DATABASE_URL="$database_url" \
  REDIS_URL="$redis_url" APP_SECRET="$app_secret"

if [ "${SKIP_BUILD:-0}" = 1 ]; then
  printf 'SKIP_BUILD=1, using the binaries already in %s (no cargo invoked)\n' "$target"
  for bin in "$server_bin" "$worker_bin"; do
    if [ ! -x "$bin" ]; then
      printf 'missing %s\n' "$bin" | tee "$out/error.txt"
      exit 2
    fi
    printf '%s mtime=%s sha256=%s\n' "${bin##*/}" \
      "$(/usr/bin/stat -f '%Sm' -t '%Y-%m-%dT%H:%M:%S' "$bin")" \
      "$(/usr/bin/shasum -a 256 "$bin" | cut -d' ' -f1)" >> "$out/binaries.txt"
  done
  printf 'build_rc=SKIPPED\n' >> "$out/rc.txt"
else
  printf 'building nudge-server + nudge-worker (-j 2, CARGO_TARGET_DIR=%s)\n' "$target"
  record "cargo build -j 2 -p nudge-server --bin nudge-server --bin nudge-worker"
  build_rc=0
  ( cd "$here/../.." && CARGO_TARGET_DIR="$target" cargo build -j 2 -p nudge-server \
      --bin nudge-server --bin nudge-worker ) > "$out/build.log" 2>&1 || build_rc=$?
  printf 'build_rc=%s\n' "$build_rc" >> "$out/rc.txt"
  if [ "$build_rc" -ne 0 ]; then
    printf 'the build failed, see out/build.log\n' | tee "$out/error.txt"
    exit 2
  fi
fi

# ---- boot the api process (consume=false) ----
printf 'starting nudge-server on %s\n' "$server_url"
record "$server_bin > out/server.log 2>&1 &"
"$server_bin" > "$out/server.log" 2>&1 &
server_pid="$!"
if ! wait_for_port "$port"; then
  printf 'the server never listened on %s\n' "$port" | tee "$out/error.txt"
  tail -30 "$out/server.log" > "$out/server-tail.txt" 2>&1 || true
  exit 1
fi

email="wf-boot-$RANDOM$(date +%s)@nudge.test"
subdomain="wfboot$(date +%s)"
signup="$(curl -s -X POST "$server_url/auth/sign-up" -H 'content-type: application/json' \
  -H "origin: $server_url" \
  -d "{\"email\":\"$email\",\"password\":\"SuperSecret123\",\"workspaceDisplayName\":\"Wf Boot\",\"subdomain\":\"$subdomain\"}")"
workspace_id="$(printf '%s' "$signup" | grep -o '"workspaceId":"[^"]*"' | head -1 | cut -d'"' -f4)"
printf '%s' "$signup" | grep -o '"accessToken":"[^"]*"' | head -1 | cut -d'"' -f4 > "$secrets.token"
access_token="$(cat "$secrets.token")"
rm -f "$secrets.token"
printf 'workspace_id=%s\n' "$workspace_id" > "$out/workspace-id.txt"
if [ -z "$workspace_id" ] || [ -z "$access_token" ]; then
  printf 'sign-up gave no workspace/token\n' | tee "$out/error.txt"
  exit 1
fi
schema="$(q "SELECT \"databaseSchema\" FROM core.workspace WHERE id = '$workspace_id'")"
application_id="$(q "SELECT id FROM core.application WHERE \"workspaceId\" = '$workspace_id' \
AND \"requestedRoleId\" IS NOT NULL ORDER BY \"createdAt\" ASC LIMIT 1")"
application_role_id="$(q "SELECT \"requestedRoleId\" FROM core.application WHERE id = '$application_id'")"
printf 'application=%s role=%s\n' "$application_id" "$application_role_id" > "$out/application.txt"
record "psql read databaseSchema + the seeded application that carries a requestedRoleId"
if [ -z "$application_id" ]; then
  printf 'no application in this workspace carries a role; the dispatcher cannot read a record event\n' \
    | tee "$out/error.txt"
  exit 1
fi

# ---- Leg A: the worker takes the consume=true mount ----
printf 'starting nudge-worker against redis %s\n' "$redis_url"
record "$worker_bin > out/worker.log 2>&1 &"
"$worker_bin" > "$out/worker.log" 2>&1 &
worker_pid="$!"
if wait_for_log "$out/worker.log" "nudge worker consuming" 90 \
  && grep -q "workflow trigger dispatcher installed" "$out/worker.log"; then
  printf 'legA_RC=0\n' >> "$out/rc.txt"
  printf 'LEG A: the worker mounted install(state, true), the four loops are spawned\n'
else
  printf 'legA_RC=1\n' >> "$out/rc.txt"
  printf 'LEG A FAIL: no consume=true mount line, worker tail:\n'
  tail -30 "$out/worker.log"
fi
grep -E "workflow trigger dispatcher installed|nudge worker consuming" "$out/worker.log" \
  > "$out/worker-mount-lines.log" 2>&1 || true

# ---- Leg B: one live DELAY step, engine-armed and engine-resumed ----
workflow_id="$(uuidgen)"
version_id="$(uuidgen)"
run_marker="wf-boot-delay"
steps=$(printf '[{"id":"step-1","name":"Delay","type":"DELAY","valid":true,"nextStepIds":[],"settings":{"input":{"delayType":"DURATION","duration":{"seconds":%s}},"outputSchema":{},"errorHandlingOptions":{"retryOnFailure":{"value":0},"continueOnFailure":{"value":false}}}}]' "$delay_seconds")
triggers=$(printf '[{"name":"Manual","type":"MANUAL","settings":{}},{"name":"%s","type":"DATABASE_EVENT","settings":{"eventName":"company.created"},"nextStepIds":["step-1"]}]' "$run_marker")

q "INSERT INTO core.workflow (id, \"universalIdentifier\", name, \"applicationId\", \"workspaceId\")
   VALUES ('$workflow_id', '$(uuidgen)', '$run_marker', '$application_id', '$workspace_id')" >/dev/null
q "INSERT INTO core.\"workflowVersion\"
     (id, \"universalIdentifier\", \"workspaceId\", \"applicationId\", \"coreWorkflowId\", status, triggers, steps)
   VALUES ('$version_id', '$(uuidgen)', '$workspace_id', '$application_id', '$workflow_id',
           'ACTIVE', '$triggers'::jsonb, '$steps'::jsonb)" >/dev/null
record "psql insert core.workflow + core.\"workflowVersion\" ACTIVE with a DELAY/${delay_seconds}s step and a company.created trigger"

created="$(curl -s -X POST "$server_url/graphql" -H 'content-type: application/json' \
  -H "authorization: Bearer $access_token" -H "origin: $server_url" \
  -d '{"query":"mutation($data: CompanyCreateInput!){ createCompany(data: $data){ id name } }","variables":{"data":{"name":"Wake Me"}}}')"
printf 'create root=%s input=%s\n' \
  "$(printf '%s' "$created" | grep -o '"data"' | head -1)" "CompanyCreateInput" > "$out/legB-create.txt"
printf 'create response (token-free): %s\n' "$(printf '%s' "$created" | tr -d '\n')" >> "$out/legB-create.txt"
record "POST /graphql createCompany (token never written to a file)"

: > "$out/legB-status.txt"
wake_seen=0
wake_claimed=0
run_status=""
prev_status=""
for _ in $(seq 1 60); do
  rows="$(q "SELECT count(*) FROM core.\"pendingWakeUp\" WHERE \"workspaceId\" = '$workspace_id'")"
  [ "${rows:-0}" -gt 0 ] && wake_seen=1
  run_status="$(q "SELECT status FROM \"$schema\".\"workflowRun\" WHERE \"coreWorkflowId\" = '$workflow_id' LIMIT 1")"
  if [ "$wake_seen" -eq 1 ] && [ "$run_status" = COMPLETED ]; then wake_claimed=1; break; fi
  if [ -n "$run_status" ] && [ "$run_status" != "$prev_status" ]; then
    printf '%s wake_rows=%s\n' "$run_status" "${rows:-0}" >> "$out/legB-status.txt"
    prev_status="$run_status"
  fi
  sleep 1
done

q "SELECT jsonb_pretty(state) FROM \"$schema\".\"workflowRun\"
   WHERE \"coreWorkflowId\" = '$workflow_id' LIMIT 1" > "$out/legB-run-state.json" 2>&1
q "SELECT count(*) FROM core.\"pendingWakeUp\" WHERE \"workspaceId\" = '$workspace_id'" > "$out/legB-wake-rows-left.txt" 2>&1
redis-cli -u "$redis_url" HKEYS "nudge:workflow:wake:v1:jobs" > "$out/legB-wake-jobs-left.txt" 2>&1 || true
redis-cli -u "$redis_url" HLEN "nudge:workflow:run:v1:jobs" > "$out/legB-run-jobs-left.txt" 2>&1 || true
grep -E "workflow wake|wake job|Workflow Wake Job|workflow run" "$out/worker.log" | tail -20 > "$out/legB-worker-evidence.txt" 2>&1 || true

{
  printf 'wake_row_armed_by_the_engine=%s\n' "$wake_seen"
  printf 'run_resumed_to_completion=%s\n' "$wake_claimed"
  printf 'final_run_status=%s\n' "${run_status:-NONE}"
} >> "$out/rc.txt"

if [ "$wake_claimed" -eq 1 ]; then
  printf 'legB_RC=0\n' >> "$out/rc.txt"
  printf 'LEG B: the running worker armed the wake-up and resumed the run to COMPLETED\n'
else
  printf 'legB_RC=1\n' >> "$out/rc.txt"
  printf 'LEG B INCONCLUSIVE: engine never reached a resumed COMPLETED run (status=%s, wake rows seen=%s)\n' \
    "${run_status:-NONE}" "$wake_seen"
fi
tail -40 "$out/server.log" > "$out/server-tail.txt" 2>&1 || true
tail -40 "$out/worker.log" > "$out/worker-tail.txt" 2>&1 || true

{
  printf 'date=%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'port=%s redis=%s database=%s schema=%s\n' "$port" "$redis_url" "$database_name" "$schema"
  printf 'worker mount lines:\n'; cat "$out/worker-mount-lines.log" 2>/dev/null
  printf 'server dispatch line:\n'
  grep -h "workflow runs opened for the event batch" "$out/server.log" 2>/dev/null | sed 's/\x1b\[[0-9;]*m//g'
  printf 'status transitions observed:\n'; cat "$out/legB-status.txt" 2>/dev/null
  printf 'rc:\n'; cat "$out/rc.txt"
} > "$out/summary.txt"

cat "$out/summary.txt"
grep -q '^legA_RC=0$' "$out/rc.txt" && grep -q '^legB_RC=0$' "$out/rc.txt"
