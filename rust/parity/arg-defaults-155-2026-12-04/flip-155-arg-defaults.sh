#!/usr/bin/env bash
# Non-vacuity flips for the #155 ARG_DEFAULTS table pin on feature/meta-converge-2.
#
# Each flip corrupts ONE class of table entry (kind mismatch, unparseable JSON, duplicated
# argument key, duplicated root row, broken lookup), runs the pin that is supposed to notice,
# and restores the file from the backup taken before the edit. A flip that stays GREEN means the
# pin has a hole for that class, so the rc lines and the failing assertion text are recorded, not
# assumed. A RED that carries no `test result:` line is a compile error, not a verdict.
#
# The corruption itself lives in corrupt.py (five labels: f1..f5) so no shell quoting sits
# between the intended Rust literal and the rewritten file.
#
# Usage: bash rust/parity/arg-defaults-155-2026-12-04/flip-155-arg-defaults.sh
# Log: /tmp/mc-flip-155.log
#
# The base leg is NOT run here: it has to be green before this script starts, otherwise a red
# marker proves nothing about the flip. See FLIP-MARKERS.txt for PRE_GREEN_RC.
set -uo pipefail

wt=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
selection=$wt/rust/crates/server/src/metadata/api/selection.rs
here=$wt/rust/parity/arg-defaults-155-2026-12-04
log=/tmp/mc-flip-155.log
tmp=/tmp/mc-flip-155-backup
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge

command -v cargo >/dev/null 2>&1 || { echo "TOOLCHAIN_MISSING=1" >> "$log"; exit 3; }

cd "$wt/rust" || exit 1
: > "$log"

disk_gate() {
  local label=$1 avail
  avail=$(/bin/df -k /System/Volumes/Data | tail -1 | awk '{print $4}')
  echo "DISK[$label] avail=$avail KiB at $(date -u +%FT%TZ)" >> "$log"
  while [ "$avail" -lt 3145728 ]; do
    echo "DISK_WAIT[$label] avail=$avail" >> "$log"
    sleep 20
    avail=$(/bin/df -k /System/Volumes/Data | tail -1 | awk '{print $4}')
  done
  if [ "$avail" -lt 8000000 ]; then
    echo "DISK_PROCEED_LOWDISK[$label] avail=$avail" >> "$log"
  fi
  return 0
}

mkdir -p "$tmp"
cp "$selection" "$tmp/selection.rs"

PIN=every_argument_default_parses_and_agrees_with_its_declared_type

# flip <corrupt-label> <name>
flip() {
  local label=$1 name=$2
  local out=/tmp/mc-flip-155-$name.log
  cp "$tmp/selection.rs" "$selection"
  if ! python3 "$here/corrupt.py" "$label" "$selection" > "$out" 2>&1; then
    echo "FLIP_RED_RC[$name]=CORRUPT_FAILED" >> "$log"
    cat "$out" >> "$log"
    cp "$tmp/selection.rs" "$selection"
    return
  fi
  grep -o 'CORRUPT_[a-z0-9]*_APPLIED=1' "$out" | head -1 >> "$log"
  grep -nE '"agentRuns", &\[\("limit"|\*name (==|!=) arg\)' "$selection" | head -4 >> "$log"
  disk_gate "$name-red"
  cargo test -j 2 -p nudge-server --lib -- "$PIN" >> "$out" 2>&1
  echo "FLIP_RED_RC[$name]=$?" >> "$log"
  grep -E "FAILED|panicked at" -A8 "$out" | head -14 >> "$log"
  grep -cE '^error' "$out" | awk -v n="$name" '{print "RED_LEG_COMPILE_ERRORS["n"]=" $1}' >> "$log"
  cp "$tmp/selection.rs" "$selection"
  RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$selection" | wc -l | tr -d ' ')
  echo "RESTORED_DIFF_LINES[$name]=$RESTORED_DIFF" >> "$log"
  disk_gate "$name-green"
  cargo test -j 2 -p nudge-server --lib -- "$PIN" >> "$log" 2>&1
  echo "FLIP_GREEN_RC[$name]=$?" >> "$log"
}

# ------------------------- F1: an Int argument gains a string-shaped default
flip f1 f1-kind-mismatch

# ------------------------- F2: a default stops parsing as JSON
flip f2 f2-unparseable-json

# ------------------------- F3: the same argument key appears twice in one row
flip f3 f3-duplicate-arg

# ------------------------- F4: the same root row appears twice in the table
flip f4 f4-duplicate-root

# ------------------------- F5: the table lookup stops answering the entry it holds
flip f5 f5-lookup-answers-nothing

cp "$tmp/selection.rs" "$selection"
RESTORED_DIFF=$(diff -u "$tmp/selection.rs" "$selection" | wc -l | tr -d ' ')
echo "RESTORED_DIFF_LINES=$RESTORED_DIFF" >> "$log"

disk_gate final
cargo test -j 2 -p nudge-server --lib -- \
  every_argument_default_parses_and_agrees_with_its_declared_type \
  every_declared_default_names_a_tabled_argument \
  declared_argument_defaults_are_the_values_the_reference_omits \
  defaulted_arguments_stay_omittable_and_still_type_check >> "$log" 2>&1
echo "FINAL_GREEN_RC=$?" >> "$log"
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$log"
