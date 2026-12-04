#!/usr/bin/env bash
# Collateral check after a shared-declaration edit in selection.rs and an enum-cast fix in
# service.rs: fmt, clippy, then one metadata::api:: run over the whole module against the lane's
# own database. Never the canonical harness — port 3040 / nudge_workspace_test belong to the gate.
set -uo pipefail
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
source "$WT/rust/tools/pg-shared.sh"
export CARGO_TARGET_DIR="$WT/rust/target"
LOG="$WT/rust/parity/metadata-stub-arms-2026-12-05/logs-wide-metadata-api${LOG_SUFFIX:-}.log"
: > "$LOG"
cd "$WT/rust" || exit 2

command -v cargo >/dev/null 2>&1 || { echo "cargo missing from PATH — env event, not a verdict"; exit 3; }
command -v psql >/dev/null 2>&1 || { echo "postgres client missing from PATH — env event"; exit 3; }

echo "START=$(date -u +%FT%TZ)" >> "$LOG"
pgrep -f test-workspace.sh >/dev/null && echo "BLOCK: canonical harness is live" >> "$LOG"
pgrep -f gate-batch >/dev/null && echo "BLOCK: a gate is live" >> "$LOG"
grep -q '^BLOCK:' "$LOG" && exit 4
echo "swap=$(sysctl -n vm.swapusage) mem=$(memory_pressure | tail -1)" >> "$LOG"

cargo fmt --all --check >> "$LOG" 2>&1; echo "FMT_RC=$?" >> "$LOG"
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings > "$LOG.clippy" 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"
echo "CLIPPY_ERRORS=$(grep -c '^error' "$LOG.clippy")" >> "$LOG"

DB=nudge_ui_parity
nudge_pg_up >> "$LOG" 2>&1; echo "DB_UP_RC=$? DB=$DB DB_STATE=$(nudge_pg_state)" >> "$LOG"
nudge_pg_recreate "$DB" >> "$LOG" 2>&1 || echo "DB_RECREATE_RC=$?" >> "$LOG"
export TEST_REDIS_URL="$(nudge_redis_url_live)"
export TEST_METADATA_REDIS_URL="$TEST_REDIS_URL"
export NUDGE_REQUIRE_REDIS_TESTS=1
echo "REDIS_URL_RESOLVED=${TEST_REDIS_URL:-<none>}" >> "$LOG"
export NUDGE_TEST_DATABASE_URL="$(nudge_pg_url "$DB")"

cargo test -j 2 -p nudge-server metadata::api:: -- --nocapture > "$LOG.db" 2>&1
echo "WIDE_RC=$?" >> "$LOG"
grep -E "^test result:" "$LOG.db" | sed 's/^/DB_RESULT=/' >> "$LOG"
grep -E "^(test .* FAILED|failures:)" "$LOG.db" | sed 's/^/DB_FAILED_LINE=/' >> "$LOG"
echo "DB_FAILED=$(grep -c '\.\.\. FAILED' "$LOG.db")" >> "$LOG"
echo "RESULT_LINES=$(grep -c '^test result:' "$LOG.db")" >> "$LOG"
echo "OS61_REFUSALS=$(grep -c 'os error 61' "$LOG.db")" >> "$LOG"
echo "ENOSPC=$(grep -ci 'no space left' "$LOG.db")" >> "$LOG"
echo "DONE=$(date -u +%FT%TZ)" >> "$LOG"
