#!/bin/sh
# Re-run every check on the MERGED tree (origin/main 69a836f7 + this lane's pin), one leg at a time.
# Stamps the environment the legs actually ran under so no result can be read as a false green:
# the two dropped-path pins are source-text and in-process router legs, so they need no database --
# the census line says whether NUDGE_TEST_DATABASE_URL was even present.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/drop-4-2026-12-05
export CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport CARGO_BUILD_JOBS=2
LOG=$D/merged-tree-legs-2026-12-05.log

{
  echo "RUN_STARTED=$(date -u +%FT%TZ)"
  echo "HEAD=$(git -C "$WT" rev-parse --short HEAD) merged_with=$(git -C "$WT" rev-parse --short origin/main)"
  echo "ENV CARGO_TARGET_DIR=$CARGO_TARGET_DIR jobs=2"
  echo "ENV NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-UNSET} TEST_REDIS_URL=${TEST_REDIS_URL:-UNSET}"
  echo "ENV gate_harness ws=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ') gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ') cargo=$(pgrep -x cargo | wc -l | tr -d ' ') rustc=$(pgrep -x rustc | wc -l | tr -d ' ')"
} > "$LOG"

cd "$WT/rust" || exit 3
command -v cargo >/dev/null || { echo "NO_CARGO_ON_PATH" >> "$LOG"; exit 3; }

cargo fmt --all --check >> "$LOG" 2>&1
echo "FMT_RC=$?" >> "$LOG"

cargo clippy -p nudge-server --all-targets -j 2 -- -D warnings > /tmp/d4m-clippy.log 2>&1
echo "CLIPPY_RC=$? clippy_error_lines=$(grep -cE '^error' /tmp/d4m-clippy.log) warnings=$(grep -cE '^warning' /tmp/d4m-clippy.log)" >> "$LOG"
grep -E '^error' /tmp/d4m-clippy.log | head -5 >> "$LOG"

sh "$D/wire-flip-2026-12-05.sh" >> /tmp/d4m-wire.out 2>&1
echo "WIRE_DRIVER_RC=$? wire_legs=$(grep -c '^== ' "$D/wire-flip-2026-12-05.log")" >> "$LOG"

python3 "$D/carrier-flip-2-2026-12-05.py" >> /tmp/d4m-carrier.out 2>&1
echo "CARRIER2_DRIVER_RC=$? verdicts=$(grep -c '^VERDICT ' "$D/carrier-flip-2-2026-12-05.log")" >> "$LOG"

echo "RUN_DONE=$(date -u +%FT%TZ) tree_dirty=$(git -C "$WT" status --short -uno | wc -l | tr -d ' ')" >> "$LOG"
cat "$LOG"
