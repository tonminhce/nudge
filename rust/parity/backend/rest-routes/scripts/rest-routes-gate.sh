set -u
export PATH="/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:/bin:/usr/bin:/usr/local/bin:/sbin:/usr/sbin"
export CARGO_TARGET_DIR=/tmp/nudge-target-rest-routes
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-routes
LOG=/tmp/rest-routes-gate.log
: > "$LOG"
cd "$WT/rust" || { echo "CD_RC=1" >> "$LOG"; exit 1; }
{
  /bin/date -u "+capturedAtUtc=%Y-%m-%dT%H:%M:%SZ"
  BR="$(/usr/bin/git -C "$WT" rev-parse --abbrev-ref HEAD)"
  SH="$(/usr/bin/git -C "$WT" rev-parse --short HEAD)"
  echo "branch=$BR"
  echo "head=$SH"
  echo "target=$CARGO_TARGET_DIR"
  echo "cargo=$(command -v cargo)"
} >> "$LOG" 2>&1

echo "=== CHECK leg (nudge-server, all targets) ===" >> "$LOG"
cargo check -j 2 -p nudge-server --all-targets >> "$LOG" 2>&1
echo "CHECK_RC=$?" >> "$LOG"

echo "=== FMT leg ===" >> "$LOG"
cargo fmt --all --check >> "$LOG" 2>&1
echo "FMT_RC=$?" >> "$LOG"

echo "=== CLIPPY leg (nudge-server, all targets) ===" >> "$LOG"
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings >> "$LOG" 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"

echo "=== WS-CLIPPY leg (workspace, all targets) ===" >> "$LOG"
cargo clippy -j 2 --workspace --all-targets -- -D warnings >> "$LOG" 2>&1
echo "WS_CLIPPY_RC=$?" >> "$LOG"

echo "=== TEST leg (rest_app) ===" >> "$LOG"
cargo test -j 2 -p nudge-server --lib -- rest_app >> "$LOG" 2>&1
echo "TEST_RC=$?" >> "$LOG"

/usr/bin/grep -E "^(CHECK|FMT|CLIPPY|WS_CLIPPY|TEST)_RC=|running [0-9]+ test|test result:" "$LOG"
