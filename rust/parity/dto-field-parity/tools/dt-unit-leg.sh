#!/bin/sh
# Filtered unit leg for the DTO tier's selection pins. Own target dir, -j 1, real exit code.
set -u
command -v cargo >/dev/null 2>&1 || { echo "NO_CARGO=1"; exit 3; }
WT=$(cd "$(dirname "$0")/../../../.." && pwd)
BODY=/tmp/dt-unit-leg-body.log
export CARGO_TARGET_DIR=/tmp/nudge-target-dto-field-parity
cd "$WT/rust" || exit 4
echo "UNIT_LEG_START=$(date -u +%H:%M:%SZ) MANIFEST=$(pwd)/Cargo.toml avail_gib=$(df -k /System/Volumes/Data | awk 'NR==2{printf "%.1f", $4/1048576}') cargo_live=$(pgrep -x cargo | wc -l | tr -d ' ') rustc_live=$(pgrep -x rustc | wc -l | tr -d ' ')"
cargo test -j 1 -p nudge-server --lib metadata::api::selection::tests > "$BODY" 2>&1
RC=$?
echo "TEST_RC=$RC"
echo "RESULT_LINES=$(grep -c 'test result:' "$BODY")"
grep -E '^test result:|^error(\[|:)|FAILED|panicked at' "$BODY" | head -25
echo "DISK_AFTER_gib=$(df -k /System/Volumes/Data | awk 'NR==2{printf "%.1f", $4/1048576}')"
echo "UNIT_LEG_DONE=$(date -u +%H:%M:%SZ)"
