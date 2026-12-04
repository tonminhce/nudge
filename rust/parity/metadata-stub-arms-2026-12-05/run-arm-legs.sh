#!/usr/bin/env bash
# One root, one leg run: fmt, clippy, the new pin, then the flip that proves it bites.
set -uo pipefail
ROOT="${1:?root name}"
PIN="${2:?pin test name}"
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
source "$WT/rust/tools/pg-shared.sh"
export CARGO_TARGET_DIR="$WT/rust/target"
LOG="$WT/rust/parity/metadata-stub-arms-2026-12-05/logs-arm-legs${LOG_SUFFIX:-}.log"
: > "$LOG"
cd "$WT/rust" || exit 2
echo "START=$(date -u +%FT%TZ) ROOT=$ROOT PIN=$PIN" >> "$LOG"
cargo fmt --all >> "$LOG" 2>&1; echo "FMT_RC=$?" >> "$LOG"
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
cargo test -j 2 -p nudge-server "$PIN" -- --nocapture > "$LOG.db" 2>&1
echo "DB_RC=$?" >> "$LOG"
grep -E "^test result:" "$LOG.db" | sed 's/^/DB_RESULT=/' >> "$LOG"
grep -E "^(test .* FAILED|failures:)" "$LOG.db" | sed 's/^/DB_FAILED_LINE=/' >> "$LOG"
echo "DB_FAILED=$(grep -c '\.\.\. FAILED' "$LOG.db")" >> "$LOG"
echo "DONE=$(date -u +%FT%TZ)" >> "$LOG"
