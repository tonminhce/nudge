#!/usr/bin/env bash
# Minimal bounded probe: warm `--lib` build + only the two metadata mutation-root pins, to confirm
# the AuthError.messages fix and the unified missing_role_failure guard turn root 9 green without
# first paying for clippy --all-targets. Aborts (ENV_KILLED, rc 6) if the leg is SIGTERM'd or yields
# no `test result:` line, so a memory kill can never read as a green.
set -uo pipefail
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
source "$WT/rust/tools/pg-shared.sh"
export CARGO_TARGET_DIR="$WT/rust/target"
PDIR="$WT/rust/parity/metadata-stub-arms-2026-12-05"
LOG="$PDIR/logs-pin-probe$(echo "${LOG_SUFFIX:-}").log"
: > "$LOG"
cd "$WT/rust" || exit 2

pgrep -f test-workspace.sh >/dev/null && { echo "BLOCK: canonical harness live" >>"$LOG"; exit 4; }
pgrep -f gate-batch >/dev/null && { echo "BLOCK: a gate is live" >>"$LOG"; exit 4; }
command -v cargo >/dev/null 2>&1 || { echo "cargo missing - env event" >>"$LOG"; exit 3; }
command -v psql >/dev/null 2>&1 || { echo "psql missing - env event" >>"$LOG"; exit 3; }

echo "START=$(date -u +%FT%TZ) swap=$(sysctl -n vm.swapusage) phys_free=$(vm_stat | awk '/Pages free/{print int($3*16384/1048576)}')MB mem=$(memory_pressure | tail -1)" >>"$LOG"

DB=nudge_ui_parity
nudge_pg_up >>"$LOG" 2>&1; echo "DB_UP_RC=$? DB=$DB DB_STATE=$(nudge_pg_state)" >>"$LOG"
nudge_pg_recreate "$DB" >>"$LOG" 2>&1 || echo "DB_RECREATE_RC=$?" >>"$LOG"
export TEST_REDIS_URL="$(nudge_redis_url_live)"
export TEST_METADATA_REDIS_URL="$TEST_REDIS_URL"
export NUDGE_REQUIRE_REDIS_TESTS=1
export NUDGE_TEST_DATABASE_URL="$(nudge_pg_url "$DB")"
echo "REDIS_URL_RESOLVED=${TEST_REDIS_URL:-<none>}" >>"$LOG"

# One substring filter compiles the lib test target once and runs both new mutation-root pins plus
# any sibling pins sharing the prefix.
cargo test -j 2 -p nudge-server --lib the_metadata_mutation_root -- --nocapture >"$LOG.body" 2>&1
RC=$?
echo "PIN_RC=$RC" >>"$LOG"
RLINES=$(grep -cE '^test result:' "$LOG.body")
echo "RESULT_LINES=$RLINES" >>"$LOG"
grep -E '^test result:' "$LOG.body" | sed 's/^/DB_RESULT=/' >>"$LOG"
echo "FAILED=$(grep -c '\.\.\. FAILED' "$LOG.body")" >>"$LOG"
grep -E '^(test .* FAILED|failures:)' "$LOG.body" | sed 's/^/DB_FAILED_LINE=/' >>"$LOG"
echo "OS61_REFUSALS=$(grep -c 'os error 61' "$LOG.body")" >>"$LOG"
echo "ENOSPC=$(grep -ci 'no space left' "$LOG.body")" >>"$LOG"

if [ "$RLINES" -eq 0 ]; then
  echo "ENV_KILLED=1 rc=$RC reason=no_test_result_line (SIGTERM/OOM => env event, NOT a verdict)" >>"$LOG"
  echo "MEM_AFTER swap=$(sysctl -n vm.swapusage) phys_free=$(vm_stat | awk '/Pages free/{print int($3*16384/1048576)}')MB" >>"$LOG"
  grep -E '^error' "$LOG.body" | head -6 | sed 's/^/COMPILE_ERR=/' >>"$LOG"
  echo "DONE=$(date -u +%FT%TZ)" >>"$LOG"
  cat "$LOG"
  exit 6
fi
echo "DONE=$(date -u +%FT%TZ)" >>"$LOG"
cat "$LOG"
