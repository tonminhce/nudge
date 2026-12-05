#!/bin/sh
# Serialize the lane's remaining proof legs into one target dir: build the binary, run the two e2e
# sections the drop moved onto the metadata plane against a server booted from this tree, then run the
# clippy leg with warnings denied. Stamps go to one log so a reader can tell a verdict from an
# environment event.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/build-e2e-clippy-2026-12-05.log
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
export PATH="/opt/homebrew/bin:$PATH"
: > "$LOG"
say() { printf '%s\n' "$*" | tee -a "$LOG"; }

say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD)"
say "ENV fleet harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') cargo=$(pgrep -x cargo | wc -l | tr -d ' ')"

cd "$WT/rust" || exit 2
say "--- build the lane binary ---"
cargo build -j 1 -p nudge-server --bin nudge-server > /tmp/at-build.log 2>&1
say "BUILD_RC=$? warnings=$(grep -c '^warning' /tmp/at-build.log)"
grep "^warning\|^error" /tmp/at-build.log | head -10 | sed 's/^/   /' | tee -a "$LOG"

say "--- boot :3043 and run the moved e2e sections ---"
sh "$D/e2e-carrier-legs.sh" >> "$LOG" 2>&1
say "E2E_SCRIPT_RC=$?"
grep -E "^(E2E_RC|FAIL_LINES|HEALTHZ|RUN_DONE|ABORT|   FAILED_LEG|DROPPED_ROUTE_LEGS)" "$D/e2e-carrier-legs-2026-12-05.log" 2>/dev/null | head -30 | sed 's/^/   /' | tee -a "$LOG"

say "--- clippy leg, warnings denied ---"
cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings > /tmp/at-clippy.log 2>&1
say "CLIPPY_RC=$? warnings=$(grep -c '^warning' /tmp/at-clippy.log) errors=$(grep -c '^error' /tmp/at-clippy.log)"
grep "^error" /tmp/at-clippy.log | head -12 | sed 's/^/   /' | tee -a "$LOG"

say "RUN_DONE=$(date -u +%FT%TZ)"
