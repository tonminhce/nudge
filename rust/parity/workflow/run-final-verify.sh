#!/bin/sh
# Final lane verification on the exact tree that will be committed: the pin legs, then the two static
# legs the canonical gate runs (fmt --check and clippy -D warnings) so this lane does not hand the batch
# a red leg. -j 1 and the lane's own target dir, never rust/target.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-tier
LOG=/tmp/wf-tier-final.log
: > "$LOG"
cd "$REPO" || exit 3
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin"
export CARGO_TARGET_DIR=/tmp/nudge-target-workflow-tier

if pgrep -f 'test-workspac[e].sh' >/dev/null || pgrep -f 'gate-batc[h].sh' >/dev/null; then
  echo "FINAL=blocked_by_gate $(date -u +%FT%TZ)" >> "$LOG"
  exit 4
fi

echo "FINAL=start $(date -u +%FT%TZ) tip=$(git rev-parse --short HEAD) dirty=$(git status --porcelain | wc -l | tr -d ' ')" >> "$LOG"
sh rust/parity/workflow/run-pin-legs.sh >> "$LOG" 2>&1
echo "LEGS_RC=$?" >> "$LOG"
cd "$REPO/rust" || exit 3
cargo fmt --all --check >> "$LOG" 2>&1
echo "FMT_RC=$?" >> "$LOG"
perl -e 'alarm shift @ARGV; exec @ARGV' 3000 cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings \
  > /tmp/wf-tier-clippy.log 2>&1
echo "CLIPPY_RC=$? warnings=$(grep -c '^warning' /tmp/wf-tier-clippy.log) errors=$(grep -c '^error' /tmp/wf-tier-clippy.log)" >> "$LOG"
grep -E "^(warning|error)" /tmp/wf-tier-clippy.log | head -6 >> "$LOG" 2>&1
cd "$REPO" || exit 3
git status --porcelain >> "$LOG" 2>&1
echo "FINAL=done $(date -u +%FT%TZ)" >> "$LOG"
