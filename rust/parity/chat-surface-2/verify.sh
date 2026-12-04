#!/bin/sh
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/chat-surface-2/rust || exit 3
export CARGO_TARGET_DIR=/tmp/nudge-target-chat-surface
LOG=/tmp/cs2-verify.log
: > "$LOG"
command -v cargo >/dev/null || { echo "NO_CARGO" >> "$LOG"; exit 3; }
cargo fmt --check -p nudge-front-app >> "$LOG" 2>&1
echo "FMT_RC=$?" >> "$LOG"
cargo test -q -p nudge-front-app --bins -j 2 >> "$LOG" 2>&1
echo "TEST_RC=$?" >> "$LOG"
cargo clippy -q -p nudge-front-app --all-targets -j 2 -- -D warnings >> "$LOG" 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"
echo "VERIFY_DONE" >> "$LOG"
