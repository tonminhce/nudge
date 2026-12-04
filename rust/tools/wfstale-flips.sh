#!/usr/bin/env bash
# Lane evidence for #248 only: proves each stale-run recovery pin can fail.
# The canonical gate owns port 3040, so this script never starts a server.
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
log="${WFSTALE_FLIP_LOG:-/tmp/wfstale-flips.log}"
db_stem="nudge_wf_stale_2"
db_name="${db_stem}_$$"
base_url="${NUDGE_TEST_BASE_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5432/postgres}"
redis_port="${WFSTALE_REDIS_PORT:-3049}"
disk_floor_kib="${WFSTALE_DISK_FLOOR_KIB:-8000000}"
: >"$log"

for tool in cargo python3 redis-cli createdb df; do
  command -v "$tool" >/dev/null 2>&1 || {
    printf 'TOOL_MISSING=%s\n' "$tool" | tee -a "$log"
    exit 3
  }
done

# -u matters: without it python block-buffers into tee, so a killed run leaves its cargo output in
# the log and loses every marker line, which is how the 00:49 leg ended up with no BASELINE_RC.
python3 -u "$root/tools/wfstale-flips.py" check | tee -a "$log"
if [ "${PIPESTATUS[0]}" -ne 0 ]; then
  printf 'ANCHOR_GUARD_TRIPPED=yes refusing to build\n' | tee -a "$log"
  exit 7
fi

disk_avail_kib="$(df -k /System/Volumes/Data | tail -1 | awk '{print $4}')"
printf 'DISK_AVAIL_KIB=%s floor=%s at=%s\n' "$disk_avail_kib" "$disk_floor_kib" "$(date -u +%FT%TZ)" | tee -a "$log"
if [ "${disk_avail_kib:-0}" -lt "$disk_floor_kib" ]; then
  printf 'DISK_GUARD_TRIPPED=yes refusing to build\n' | tee -a "$log"
  exit 4
fi

createdb --maintenance-db="$base_url" "$db_name" >>"$log" 2>&1 || {
  printf 'DB_READY=0\n' | tee -a "$log"
  exit 5
}
printf 'DB_READY=1\n' | tee -a "$log"

redis_pid=""
chosen=""
# A foreign (non-Redis) listener answers redis-cli with a protocol error, not a refusal, so it has to
# be skipped too: binding a second redis-server there fails silently and every redis leg reads IoError.
for candidate in $(seq "$redis_port" $((redis_port + 9))); do
  probe="$(redis-cli -p "$candidate" ping 2>&1)"
  case "$probe" in
    *PONG*)
      printf 'REDIS_PORT_BUSY=%s\n' "$candidate" | tee -a "$log"
      continue
      ;;
    *rror*)
      printf 'REDIS_PORT_FOREIGN=%s probe=%s\n' "$candidate" "$(printf '%s' "$probe" | head -1)" | tee -a "$log"
      continue
      ;;
    *)
      chosen="$candidate"
      break
      ;;
  esac
done
if [ -z "$chosen" ]; then
  printf 'REDIS_PORT_FREE_FOUND=0 refusing to share a redis with another lane\n' | tee -a "$log"
  exit 6
fi
redis_port="$chosen"
redis-server --port "$redis_port" --save '' --appendonly no >/dev/null 2>&1 &
redis_pid=$!
for _ in 1 2 3 4 5 6 7 8 9 10; do
  redis-cli -p "$redis_port" ping 2>/dev/null | grep -q PONG && break
  sleep 1
done
if ! redis-cli -p "$redis_port" ping 2>/dev/null | grep -q PONG; then
  printf 'REDIS_READY=0\n' | tee -a "$log"
  [ -n "${redis_pid:-}" ] && kill "$redis_pid" >/dev/null 2>&1
  exit 6
fi
printf 'REDIS_READY=1\n' | tee -a "$log"
printf 'REDIS_PORT=%s owner=lane\n' "$redis_port" | tee -a "$log"

cleanup() {
  [ -n "${redis_pid:-}" ] && kill "$redis_pid" >/dev/null 2>&1
  dropdb --maintenance-db="$base_url" --if-exists "$db_name" >/dev/null 2>&1
  return 0
}
trap cleanup EXIT

export WFSTALE_ROOT="$root"
export WFSTALE_DB_NAME="$db_name"
export WFSTALE_BASE_URL="$base_url"
export WFSTALE_REDIS_PORT="$redis_port"
export WFSTALE_FLIP_LOG="$log"
export WFSTALE_DISK_FLOOR_KIB="$disk_floor_kib"

python3 -u "$root/tools/wfstale-flips.py" run | tee -a "$log"
exit "${PIPESTATUS[0]}"
