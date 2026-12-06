#!/usr/bin/env bash
# Two nudge-server processes, one database, one redis: the mutation runs on the node that
# holds no subscriber and the frame is read from the node that does.
set -uo pipefail

cd "$(dirname "$0")/.."

base_database_url="${BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5432/postgres}"
database_name="${DATABASE_NAME:-nudge_bus_two_proc_$$}"
redis_url="${REDIS_URL:-redis://127.0.0.1:6397/7}"
port_a="${PORT_A:-3061}"
port_b="${PORT_B:-3062}"
capture_dir="${CAPTURE_DIR:-parity/events/outbox/two-process-$(date +%Y-%m-%d)}"
binary="${BINARY:-./target/debug/nudge-server}"
email="bus-$RANDOM$(date +%s)@nudge.test"
password='SuperSecret123'
event_stream_id="two-proc-$(date +%s)"
workspace_url="http://127.0.0.1:${port_a}"
database_url="${base_database_url%/*}/${database_name}"
secrets="/tmp/nudge_bus_two_proc_$$"
boot_pid=""
node_a_pid=""
node_b_pid=""
sse_pid=""
monitor_pid=""

mkdir -p "$capture_dir"
umask 077
: > "$secrets"
: > "$capture_dir/commands.txt"

record() {
  printf '%s\n' "$*" >> "$capture_dir/commands.txt"
}

stop_all() {
  [ -n "$sse_pid" ] && kill "$sse_pid" >/dev/null 2>&1
  [ -n "$monitor_pid" ] && kill "$monitor_pid" >/dev/null 2>&1
  [ -n "$node_b_pid" ] && kill "$node_b_pid" >/dev/null 2>&1
  [ -n "$node_a_pid" ] && kill "$node_a_pid" >/dev/null 2>&1
  rm -f "$secrets"
}
trap stop_all EXIT

psql_at() {
  psql "$database_url" -tAc "$1"
}

wait_for_port() {
  for _ in $(seq 1 90); do
    if nc -z -G 1 127.0.0.1 "$1" >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done
  return 1
}

boot_node() {
  local port="$1" log="$2" skip="$3"
  record "NODE_PORT=$port SERVER_URL=$workspace_url FRONTEND_URL=$workspace_url PG_DATABASE_URL=$database_url REDIS_URL=$redis_url APP_SECRET=<file 0600> SKIP_MIGRATIONS=$skip $binary >$log 2>&1 &"
  NODE_PORT="$port" SERVER_URL="$workspace_url" FRONTEND_URL="$workspace_url" \
    PG_DATABASE_URL="$database_url" REDIS_URL="$redis_url" APP_SECRET="$app_secret" \
    SKIP_MIGRATIONS="$skip" "$binary" >"$log" 2>&1 &
  boot_pid="$!"
  if ! wait_for_port "$port"; then
    printf 'node on %s did not answer, see %s\n' "$port" "$log" >&2
    tail -20 "$log" >&2
    kill "$boot_pid" >/dev/null 2>&1
    exit 1
  fi
}

if ! createdb --maintenance-db="$base_database_url" "$database_name"; then
  printf 'Could not create %s\n' "$database_name" >&2
  exit 1
fi
record "createdb --maintenance-db=$base_database_url $database_name"
for extension in 'uuid-ossp' unaccent citext; do
  psql "$database_url" -c "CREATE EXTENSION IF NOT EXISTS \"$extension\"" >/dev/null
  record "psql $database_url -c 'CREATE EXTENSION IF NOT EXISTS \"$extension\"'"
done

app_secret="$(uuidgen)$(uuidgen)"
record "APP_SECRET generated into a 0600 file, never written to the capture"

printf 'booting node A (subscriber) on %s and node B (mutating) on %s\n' "$port_a" "$port_b"
boot_node "$port_a" "$capture_dir/node-a.boot.log" false
node_a_pid="$boot_pid"
boot_node "$port_b" "$capture_dir/node-b.boot.log" true
node_b_pid="$boot_pid"
printf '%s\n%s\n' "$node_a_pid" "$node_b_pid" > "$capture_dir/pids.txt"

# The dropped REST /auth/sign-up route is carried by the metadata root, which answers 200 with the
# token under tokens.accessOrWorkspaceAgnosticToken and the workspace under
# availableWorkspacesForSignUp. The root takes no subdomain, so the workspace keeps the server's own.
sign_up="$(curl -s -X POST "$workspace_url/metadata" \
  -H 'content-type: application/json' \
  -H "origin: $workspace_url" \
  -d "{\"query\":\"mutation signUp(\$email: String!, \$password: String!, \$captchaToken: String!, \$locale: String!, \$verifyEmailRedirectPath: String!, \$affiliatePartnerName: String!) { signUp(email: \$email, password: \$password, captchaToken: \$captchaToken, locale: \$locale, verifyEmailRedirectPath: \$verifyEmailRedirectPath, affiliatePartnerName: \$affiliatePartnerName) { tokens { accessOrWorkspaceAgnosticToken { token } } availableWorkspaces { availableWorkspacesForSignUp { id } } } }\",\"variables\":{\"email\":\"$email\",\"password\":\"$password\",\"captchaToken\":\"\",\"locale\":\"en\",\"verifyEmailRedirectPath\":\"/verify\",\"affiliatePartnerName\":\"\"}}")"
record "curl -s -X POST $workspace_url/metadata -d 'signUp(email,password,captchaToken,locale,verifyEmailRedirectPath,affiliatePartnerName)' (response body kept in $secrets only)"
printf '%s' "$sign_up" > "$secrets.signup"
workspace_id="$(printf '%s' "$sign_up" | grep -o '"availableWorkspacesForSignUp":\[{"id":"[^"]*"' | head -1 | cut -d'"' -f4)"
access_token="$(printf '%s' "$sign_up" | grep -o '"accessOrWorkspaceAgnosticToken":{"token":"[^"]*"' | head -1 | cut -d'"' -f4)"
if [ -z "$workspace_id" ] || [ -z "$access_token" ]; then
  printf 'sign-up did not return a workspace id and token\n' >&2
  exit 1
fi
printf '%s' "$workspace_id" > "$capture_dir/workspace-id.txt"

graphql() {
  local port="$1" document="$2"
  curl -s -X POST "http://127.0.0.1:${port}/graphql" \
    -H 'content-type: application/json' \
    -H "authorization: Bearer ${access_token}" \
    -H "origin: $workspace_url" \
    -d "$document"
}

metadata() {
  local port="$1" document="$2"
  curl -s -X POST "http://127.0.0.1:${port}/metadata" \
    -H 'content-type: application/json' \
    -H "authorization: Bearer ${access_token}" \
    -H "origin: $workspace_url" \
    -d "$document"
}

subscribe_stream() {
  curl -sN --max-time 120 -X POST "$workspace_url/metadata" \
    -H 'content-type: application/json' \
    -H 'accept: text/event-stream' \
    -H "authorization: Bearer ${access_token}" \
    -H "origin: $workspace_url" \
    -d "{\"query\":\"subscription { onEventSubscription(eventStreamId: \\\"$event_stream_id\\\") { eventStreamId } }\"}"
}

record "curl -sN --max-time 120 -X POST $workspace_url/metadata -H 'accept: text/event-stream' -d 'subscription { onEventSubscription(eventStreamId: \"$event_stream_id\") { eventStreamId } }' > $capture_dir/subscriber-node-a.sse.txt &"
subscribe_stream > "$capture_dir/subscriber-node-a.sse.txt" 2>&1 &
sse_pid=$!
sleep 2

add_query_document='{"query":"mutation { addQueryToEventStream(input: {eventStreamId: \"'"$event_stream_id"'\", queryId: \"bus-query\", operationSignature: {objectNameSingular: \"company\", variables: {}, fields: {id: true, name: true}}}) }"}'
record "curl -s -X POST $workspace_url/metadata -d '$add_query_document'"
printf 'addQueryToEventStream: %s\n' "$(metadata "$port_a" "$add_query_document")" > "$capture_dir/add-query-node-a.txt"

channel_id="$(python3 - "$event_stream_id" <<'PY'
import sys
import uuid

print(uuid.uuid5(uuid.UUID('6ba7b810-9dad-11d1-80b4-00c04fd430c8'), sys.argv[1]))
PY
)"
channel="EVENT_STREAM_CHANNEL:${workspace_id}:${channel_id}"
record "python3 - \"$event_stream_id\" -> uuid.uuid5(UUID('6ba7b810-9dad-11d1-80b4-00c04fd430c8'), event_stream_id)"
{
  printf 'event_stream_id=%s\n' "$event_stream_id"
  printf 'workspace_id=%s\n' "$workspace_id"
  printf 'channel_id(uuid5)=%s\n' "$channel_id"
  printf 'channel=%s\n' "$channel"
} > "$capture_dir/channel.txt"

rediscli() {
  redis-cli -u "$redis_url" "$@"
}

record "redis-cli -u $redis_url SMEMBERS workspace:$workspace_id:activeStreams"
record "redis-cli -u $redis_url PUBSUB NUMSUB $channel"
{
  printf 'active streams seen by node B: '
  rediscli SMEMBERS "workspace:${workspace_id}:activeStreams"
  printf 'subscribers on the channel: '
  rediscli PUBSUB NUMSUB "$channel"
} > "$capture_dir/bus-before.txt"

(redis-cli -u "$redis_url" MONITOR 2>/dev/null | grep --line-buffered -F "$channel" \
  > "$capture_dir/redis-monitor.txt") &
monitor_pid=$!
sleep 1

stamp="$(date +%s)"
company_name="CrossProcessA$stamp"
create_document="{\"query\":\"mutation { createCompany(data: {name: \\\"$company_name\\\", domainName: {primaryLinkUrl: \\\"cross-process-a$stamp.test\\\"}}) { id name } }\"}"
record "curl -s -X POST http://127.0.0.1:$port_b/graphql -d '$create_document'"
graphql "$port_b" "$create_document" > "$capture_dir/mutation-node-b-create.json"
company_id="$(grep -o '"id":"[^"]*"' "$capture_dir/mutation-node-b-create.json" | head -1 | cut -d'"' -f4)"
sleep 3

{
  printf 'active streams seen by node B: '
  rediscli SMEMBERS "workspace:${workspace_id}:activeStreams"
  printf 'subscribers on the channel: '
  rediscli PUBSUB NUMSUB "$channel"
} > "$capture_dir/bus-after.txt"

second_name="CrossProcessB$stamp"
second_document="{\"query\":\"mutation { createCompany(data: {name: \\\"$second_name\\\", domainName: {primaryLinkUrl: \\\"cross-process-b$stamp.test\\\"}}) { id name } }\"}"
record "curl -s -X POST http://127.0.0.1:$port_b/graphql -d '$second_document'"
graphql "$port_b" "$second_document" > "$capture_dir/mutation-node-b-second.json"
second_id="$(grep -o '"id":"[^"]*"' "$capture_dir/mutation-node-b-second.json" | head -1 | cut -d'"' -f4)"

merge_document="{\"query\":\"mutation { mergeCompanies(ids: [\\\"$company_id\\\", \\\"$second_id\\\"], conflictPriorityIndex: 0) { id name } }\"}"
record "curl -s -X POST http://127.0.0.1:$port_b/graphql -d '$merge_document'"
graphql "$port_b" "$merge_document" > "$capture_dir/mutation-node-b-merge.json"

merge_query="SELECT status, count(*) FROM core.\\\"databaseEvent\\\" WHERE \\\"workspaceId\\\" = '$workspace_id' GROUP BY status"
record "psql $database_url -tAc '$merge_query'"
psql_at "SELECT status, count(*) FROM core.\"databaseEvent\" WHERE \"workspaceId\" = '$workspace_id' GROUP BY status" \
  > "$capture_dir/outbox-status-immediately-after-merge.txt"
record "psql $database_url -tAc 'SELECT \"eventName\", status, count(*) FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $workspace_id GROUP BY 1,2'"
psql_at "SELECT \"eventName\", status, count(*) FROM core.\"databaseEvent\" WHERE \"workspaceId\" = '$workspace_id' GROUP BY 1,2 ORDER BY 1" \
  > "$capture_dir/outbox-events-immediately-after-merge.txt"
sleep 8
psql_at "SELECT status, count(*) FROM core.\"databaseEvent\" WHERE \"workspaceId\" = '$workspace_id' GROUP BY status" \
  > "$capture_dir/outbox-status-after-relay-ticks.txt"
psql_at "SELECT \"eventName\", status, count(*) FROM core.\"databaseEvent\" WHERE \"workspaceId\" = '$workspace_id' GROUP BY 1,2 ORDER BY 1" \
  > "$capture_dir/outbox-events-after-relay-ticks.txt"

kill "$monitor_pid" >/dev/null 2>&1
monitor_pid=""
kill "$sse_pid" >/dev/null 2>&1
wait "$sse_pid" 2>/dev/null
sse_pid=""

for node in a b; do
  grep -iE "relay|outbox|event stream|migration|listening|error" "$capture_dir/node-${node}.boot.log" \
    > "$capture_dir/node-${node}.relay.log" || true
done

crossed="$(grep -c "$company_name" "$capture_dir/subscriber-node-a.sse.txt" || true)"
merged="$(grep -c '"action":"updated"' "$capture_dir/subscriber-node-a.sse.txt" || true)"
frames="$(grep -c '^data: ' "$capture_dir/subscriber-node-a.sse.txt" || true)"
record_frames="$(grep -c '"objectRecordEventsWithQueryIds":\[{' "$capture_dir/subscriber-node-a.sse.txt" || true)"
empty_frames="$(grep -c '"objectRecordEventsWithQueryIds":\[\]' "$capture_dir/subscriber-node-a.sse.txt" || true)"
wire_upserted="$(grep -c '\\"action\\":\\"upserted\\"' "$capture_dir/redis-monitor.txt" || true)"
sse_upserted="$(grep -c '"action":"upserted"' "$capture_dir/subscriber-node-a.sse.txt" || true)"
{
  printf 'date: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  printf 'node A pid %s port %s holds the event stream\n' "$node_a_pid" "$port_a"
  printf 'node B pid %s port %s ran the mutations\n' "$node_b_pid" "$port_b"
  printf 'database %s, redis %s\n' "$database_name" "$redis_url"
  printf 'frames naming the company created on node B that reached node A: %s\n' "$crossed"
  printf 'event frames written to the node A subscriber: %s\n' "$frames"
  printf 'frames with at least one record event: %s, empty frames: %s\n' "$record_frames" "$empty_frames"
  printf 'frames carrying an updated company action (merge plane): %s\n' "$merged"
  printf 'upserted batches published on the channel: %s, upserted frames reaching the subscriber: %s\n' \
    "$wire_upserted" "$sse_upserted"
  printf 'redis state before the mutation: %s\n' "$(tr '\n' ' ' < "$capture_dir/bus-before.txt")"
  printf 'redis state after the mutation: %s\n' "$(tr '\n' ' ' < "$capture_dir/bus-after.txt")"
  printf 'redis MONITOR lines naming this channel: %s\n' "$(wc -l < "$capture_dir/redis-monitor.txt" | tr -d ' ')"
  printf 'relay/metadata rotation warnings in node A log: %s\n' "$(grep -icE 'relay|rotating the relayed' "$capture_dir/node-a.boot.log" || true)"
  printf 'relay/metadata rotation warnings in node B log: %s\n' "$(grep -icE 'relay|rotating the relayed' "$capture_dir/node-b.boot.log" || true)"
} > "$capture_dir/summary.txt"

psql_at "SELECT status, count(*) FROM core.\"databaseEvent\" GROUP BY status" \
  > "$capture_dir/outbox-status-whole-database.txt"

cat "$capture_dir/summary.txt"
printf 'captures in %s\n' "$capture_dir"
