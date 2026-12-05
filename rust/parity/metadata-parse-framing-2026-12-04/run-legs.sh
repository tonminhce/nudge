#!/bin/sh
# Legs required before the framing push: host clippy with -D warnings, then the metadata::api module
# suite. NUDGE_TEST_DATABASE_URL is emptied on purpose: both writable databases are held (the gate
# harness owns nudge_workspace_test, the ledger instrument owns nudge_ui_parity), so the DB-gated legs
# must not run from here. The framing pin itself is pure and needs neither service.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
export CARGO_TARGET_DIR="$WT/rust/target"
export NUDGE_TEST_DATABASE_URL=""
export NUDGE_REQUIRE_REDIS_TESTS=""
LOG=${LOG:-/tmp/mc-ae-legs.log}
: > "$LOG"
cd "$WT/rust" || exit 3
echo "FMT_START=$(date -u +%FT%TZ)" >> "$LOG"
cargo fmt --all --check >> "$LOG" 2>&1
echo "FMT_RC=$?" >> "$LOG"
echo "CLIPPY_START=$(date -u +%FT%TZ)" >> "$LOG"
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings >> "$LOG" 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"
echo "TEST_START=$(date -u +%FT%TZ)" >> "$LOG"
cargo test -p nudge-server --lib metadata::api >> "$LOG" 2>&1
echo "TEST_RC=$?" >> "$LOG"
grep -c "^error" "$LOG" | sed 's/^/LOG_ERROR_LINES=/' >> "$LOG"
grep "^test result:" "$LOG" | tail -2 >> "$LOG"
echo "LEGS_DONE=$(date -u +%FT%TZ)" >> "$LOG"
