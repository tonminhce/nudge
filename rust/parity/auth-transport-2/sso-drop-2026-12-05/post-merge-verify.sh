#!/bin/sh
# Post-merge verification for the auth-transport lane: formatting, the three-route drop proof suite
# (baseline + three flips + restore), and the clippy leg the batch gate runs. Everything builds into
# the lane's own target dir at -j 1; the canonical harness is never invoked from a lane.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
OUT=$D/post-merge-verify-2026-12-06.log
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport
export PATH="/opt/homebrew/bin:$PATH"
: > "$OUT"
say() { printf '%s\n' "$*" | tee -a "$OUT"; }

command -v cargo rustfmt >/dev/null || { say "ENV_MISSING cargo or rustfmt absent from PATH"; exit 4; }
say "RUN_STARTED=$(date -u +%FT%TZ) HEAD=$(git -C "$WT" rev-parse --short HEAD)"
say "ENV fleet cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ') harness=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')"

cd "$WT/rust" || exit 2
cargo fmt --all --check >> "$OUT" 2>&1
say "FMT_RC=$?"

sh "$D/three-route-drop-flip.sh" >> "$OUT" 2>&1
say "FLIP_SUITE_WRAPPER_RC=$?"

cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings > /tmp/clippy-auth-transport-postmerge.log 2>&1
say "CLIPPY_RC=$?"
grep -c '^error' /tmp/clippy-auth-transport-postmerge.log | sed 's/^/CLIPPY_ERROR_LINES=/' | tee -a "$OUT"
tail -4 /tmp/clippy-auth-transport-postmerge.log | sed 's/^/   CLIPPY /' | tee -a "$OUT"

say "WORKTREE_DIRTY=$(git -C "$WT" status --porcelain | wc -l | tr -d ' ')"
say "RUN_DONE=$(date -u +%FT%TZ)"
