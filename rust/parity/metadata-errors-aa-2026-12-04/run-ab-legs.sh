#!/bin/sh
# Sequential legs for the metadata error-location block: static legs, the wire re-capture with a
# freshly built binary, then the flip suite. One log, one rc marker per leg, so a green claim can
# only come from a line stamped in this file.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-errors-aa-2026-12-04
LOG=${LOG:-/tmp/mc-aa-loc-legs.log}
: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "LEGS_START=$(date -u +%FT%TZ)"
df -k /Users/tonminh-mac | tail -1 | awk '{print "PRECHECK_FREE_KIB="$4}'
command -v cargo python3 git >/dev/null 2>&1 || { say "TOOL_MISSING=1"; exit 3; }

cd "$WT/rust" || exit 3
cargo fmt --all --check >> "$LOG" 2>&1
say "FMT_RC=$?"

CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo clippy -j 2 -p nudge-server --lib \
  >> "$LOG" 2>&1
say "CLIPPY_RC=$?"

cargo build -j 2 -p nudge-server >> "$LOG" 2>&1
say "BUILD_RC=$?"
stat -f 'BIN_MTIME=%Sm BIN_BYTES=%z' -t '%FT%TZ' "$WT/rust/target/debug/nudge-server" >> "$LOG" 2>&1

sh "$PDIR/error-leg.sh" >> "$LOG" 2>&1
say "ERROR_LEG_RC=$?"
python3 "$PDIR/compare-legs.py" >> "$LOG" 2>&1
say "COMPARE_RC=$?"

sh "$PDIR/flip-pins.sh" >> "$LOG" 2>&1
say "LOCATIONS_FLIP_RC=$?"

GROUP=root-fields sh "$PDIR/flip-pins.sh" >> "$LOG" 2>&1
say "ROOT_FLIP_RC=$?"

GROUP=check-user sh "$PDIR/flip-pins.sh" >> "$LOG" 2>&1
say "CHECK_USER_FLIP_RC=$?"

GROUP=type-ref sh "$PDIR/flip-pins.sh" >> "$LOG" 2>&1
say "TYPE_REF_FLIP_RC=$?"

GROUP=content-type sh "$PDIR/flip-pins.sh" >> "$LOG" 2>&1
say "CONTENT_TYPE_FLIP_RC=$?"

export NUDGE_TEST_DATABASE_URL='postgres://postgres:postgres@127.0.0.1:5444/nudge_aa310_flip'
export TEST_REDIS_URL='redis://127.0.0.1:6391/14'
export TEST_METADATA_REDIS_URL='redis://127.0.0.1:6380/15'
cargo test -j 2 -p nudge-server --lib metadata::api > /tmp/mc-module-suite.out 2>&1
say "MODULE_RC=$?"
grep -E '^test result:' /tmp/mc-module-suite.out | head -1 >> "$LOG"
say "MODULE_FAILED=$(grep -c '\.\.\. FAILED' /tmp/mc-module-suite.out)"
say "MODULE_COMPILE_ERRORS=$(grep -E '^error' /tmp/mc-module-suite.out | grep -vc 'error: test failed')"

# The flip groups restore their snapshots with `cp`, which moves the source mtimes past the binary
# built above, so `introspection-leg.sh` would refuse to run. Rebuild for it.
cargo build -j 2 -p nudge-server --bin nudge-server >> "$LOG" 2>&1
say "BUILD_FOR_INTROSPECTION_RC=$?"
sh "$PDIR/introspection-leg.sh" >> "$LOG" 2>&1
say "INTROSPECTION_LEG_RC=$?"

cargo fmt --all --check >> "$LOG" 2>&1
say "FMT_RECHECK_RC=$?"
git -C "$WT" diff --stat -- rust/crates/server/src/metadata/api >> "$LOG" 2>&1
say "FINAL_DIRTY_LINES=$(git -C "$WT" diff -- rust/crates/server/src/metadata/api | wc -l | tr -d ' ')"

say "--- copied from /tmp/mc-locations-flip.log ---"
cat /tmp/mc-locations-flip.log >> "$LOG" 2>&1
say "--- copied from /tmp/mc-root-fields-flip.log ---"
cat /tmp/mc-root-fields-flip.log >> "$LOG" 2>&1
say "--- copied from /tmp/mc-check-user-flip.log ---"
cat /tmp/mc-check-user-flip.log >> "$LOG" 2>&1
say "--- copied from /tmp/mc-type-ref-flip.log ---"
cat /tmp/mc-type-ref-flip.log >> "$LOG" 2>&1
say "--- copied from /tmp/mc-content-type-flip.log ---"
cat /tmp/mc-content-type-flip.log >> "$LOG" 2>&1

df -k /Users/tonminh-mac | tail -1 | awk '{print "POSTCHECK_FREE_KIB="$4}'
say "LEGS_DONE=$(date -u +%FT%TZ)"
grep -E '^(FMT_RC|CLIPPY_RC|BUILD_RC|ERROR_LEG_RC|COMPARE_RC|LOCATIONS_FLIP_RC|ROOT_FLIP_RC|CHECK_USER_FLIP_RC|TYPE_REF_FLIP_RC|CONTENT_TYPE_FLIP_RC|MODULE_RC|MODULE_FAILED|FMT_RECHECK_RC)=' "$LOG"
