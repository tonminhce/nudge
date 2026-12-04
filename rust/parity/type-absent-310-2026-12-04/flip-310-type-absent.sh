#!/bin/sh
# Non-vacuity driver for the #310 metadata declarations.
#
# Each label rewrites one product-code anchor in selection.rs, runs the pin, and restores the file from
# a copy taken before the corruption: the declarations themselves are uncommitted at this point, so a
# git checkout would discard the change under test along with the corruption.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
SRC=$WT/rust/crates/server/src/metadata/api/selection.rs
PDIR=$WT/rust/parity/type-absent-310-2026-12-04
LOG=${LOG:-/tmp/aa310-flip.log}
KEEP=/tmp/aa310-selection.pristine
FILTER=the_type_answer_publishes_the_rich_text_body
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge
export NUDGE_TEST_DATABASE_URL='postgres://postgres:postgres@127.0.0.1:5444/nudge_aa310_flip'
export TEST_REDIS_URL='redis://127.0.0.1:6391/14'
export TEST_METADATA_REDIS_URL='redis://127.0.0.1:6380/15'
THRESHOLD=8000000

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
command -v cargo createdb > /dev/null || { say "ENV_MISSING=1"; exit 3; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
say "DISK avail=$(df -k /Users/tonminh-mac | tail -1 | awk '{print $4}') KiB at=$(date -u +%FT%TZ)"
AVAIL=$(df -k /Users/tonminh-mac | tail -1 | awk '{print $4}')
[ "$AVAIL" -gt "$THRESHOLD" ] || { say "DISK_LOW=$AVAIL"; exit 4; }

PGHOST=127.0.0.1 PGPORT=5444 dropdb --if-exists nudge_aa310_flip >> "$LOG" 2>&1
PGHOST=127.0.0.1 PGPORT=5444 createdb nudge_aa310_flip >> "$LOG" 2>&1
say "CREATEDB_RC=$?"

cp "$SRC" "$KEEP"
say "PRISTINE_BYTES=$(wc -c < "$KEEP" | tr -d ' ')"

cd "$WT/rust" || exit 1

leg() {
  tag=$1
  out=/tmp/aa310-flip-$tag.log
  cargo test -j 2 -p nudge-server --lib "$FILTER" > "$out" 2>&1
  rc=$?
  say "LEG[$tag] rc=$rc compile_error_lines=$(grep -c '^error' "$out") test_result_lines=$(grep -c '^test result:' "$out") failed_lines=$(grep -c '^test .* FAILED\|failures:' "$out")"
  return $rc
}

module_leg() {
  cargo test -j 2 -p nudge-server --lib metadata::api > /tmp/aa310-flip-module.log 2>&1
  rc=$?
  say "MODULE[$1] rc=$rc results=$(grep '^test result:' /tmp/aa310-flip-module.log | tr '\n' ';') failed=$(grep -c '^test .* \.\.\. FAILED' /tmp/aa310-flip-module.log)"
  return $rc
}

leg pre-green
say "PRE_GREEN_RC=$?"
module_leg pre

for label in f1 f2 f3 f4 f5 f6 f7; do
  python3 "$PDIR/corrupt.py" "$label" "$SRC" >> "$LOG" 2>&1 || { say "CORRUPT_${label}_FAILED=1"; break; }
  say "ANCHOR_BYTES_AFTER=$(wc -c < "$SRC" | tr -d ' ')"
  leg "$label-red"
  say "FLIP_RED_RC[$label]=$?"
  say "RED_LEG_COMPILE_ERRORS[$label]=$(grep -c '^error\[' /tmp/aa310-flip-$label-red.log)"
  say "RED_LEG_FAILED_TESTS[$label]=$(grep -c '^test .* \.\.\. FAILED' /tmp/aa310-flip-$label-red.log)"
  grep -m 6 -E "assertion|left|right|panicked" /tmp/aa310-flip-$label-red.log | sed 's/^/    OFFENDER /' >> "$LOG"
  cp "$KEEP" "$SRC"
  say "RESTORED_DIFF_LINES=$(diff "$KEEP" "$SRC" | grep -c .)"
  leg "$label-green"
  say "FLIP_GREEN_RC[$label]=$?"
done

leg final-green
say "FINAL_GREEN_RC=$?"
module_leg post
cargo fmt --all --check >> "$LOG" 2>&1
say "FMT_CHECK_RC=$?"
cargo clippy -j 2 -p nudge-server --lib -- -D warnings > /tmp/aa310-flip-clippy.log 2>&1
say "CLIPPY_RC=$?"
say "CLIPPY_WARNING_LINES=$(grep -c '^warning' /tmp/aa310-flip-clippy.log)"
say "SRC_LINES_AFTER=$(wc -l < "$SRC" | tr -d ' ')"
say "GIT_STATUS_AFTER=$(git -C "$WT" status --short | sed 's/$/;/' | tr -d '\n')"
say "DISK avail=$(df -k /Users/tonminh-mac | tail -1 | awk '{print $4}') KiB at=$(date -u +%FT%TZ)"
say "FLIP_DONE=$(date -u +%FT%TZ)"
