#!/bin/sh
# Flip suite for the metadata payload-framing pin: every mechanism that decides which layer answers a
# `POST /metadata` body is removed once, on its own, and must turn at least one leg red.
#
# A flip that leaves the pin green means the mechanism is dead code or no leg reads it, so each row
# records WHICH leg failed (the assertion messages carry the leg name) rather than only that
# something failed. Restores are compared byte-for-byte against a snapshot taken before the first edit.
#
# The pin is pure: it calls the payload functions directly, so no database or redis is contacted and
# NUDGE_TEST_DATABASE_URL is deliberately emptied to keep this off the ledger instrument's database.
#
# This variant differs from flip-pins.sh in two ways the resolution mutants need: the filter is the whole
# `metadata::api::tests::` module, because `an_unresolvable_operation_...` and
# `a_non_string_operation_name_...` are separate pins from `a_metadata_payload_is_refused...`, and the
# snapshot covers `graphql.rs` too, because `multiple-operations-take-the-first` mutates
# `matched_operation` there.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-parse-framing-2026-12-04
MUT=$PDIR/flip_mutate.py
API=$WT/rust/crates/server/src/metadata/api.rs
GQL=$WT/rust/crates/server/src/metadata/api/graphql.rs
GROUP=${GROUP:-parse-framing}
TEST=${TEST:-metadata::api::tests::}
FILES="$API $GQL"
SNAP=${SNAP:-/tmp/mc-$GROUP-snap}
LOG=${LOG:-/tmp/mc-$GROUP-resolution-flip.log}
OUT=/tmp/mc-$GROUP-resolution-test.out

export NUDGE_TEST_DATABASE_URL=
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WT/rust/target}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "FLIP_START=$(date -u +%FT%TZ)"
say "GROUP=$GROUP TEST_FILTER=$TEST MUTANTS=$(python3 "$MUT" names "$GROUP" | tr '\n' ' ')"
say "TIP=$(git -C "$WT" rev-parse --short HEAD) WORKTREE_DIRTY=$(git -C "$WT" status --porcelain rust/crates | wc -l | tr -d ' ')"
mkdir -p "$SNAP" || exit 3
for f in $FILES; do cp "$f" "$SNAP/$(basename "$f")" || exit 3; done
python3 "$MUT" anchors >> "$LOG" 2>&1
say "ANCHOR_CENSUS_RC=$?"
git -C "$WT" diff -- $FILES > "$SNAP/baseline.patch" || exit 3
say "BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"

run_leg() {
  cargo test -j 2 -p nudge-server --lib -- $TEST > "$OUT" 2>&1
  echo "$?"
}

# `error: test failed` is cargo's own summary line, and it is present precisely because a leg went
# red, so it cannot be counted as a compile error. Only rustc diagnostics may make a red leg fake.
compile_errors() {
  grep -E '^error' "$OUT" | grep -vc 'error: test failed'
}

leg_evidence() {
  name=$1
  mkdir -p "$SNAP/panic"
  grep -A 8 'panicked at' "$OUT" > "$SNAP/panic/$name.txt"
  say "FLIP_${name}_PANIC_LINES=$(wc -l < "$SNAP/panic/$name.txt" | tr -d ' ') PANICING_TESTS=$(grep -c 'panicked at' "$SNAP/panic/$name.txt")"
  say "FLIP_${name}_EXPECT_HITS=$(grep -c "$2" "$SNAP/panic/$name.txt")"
  say "FLIP_${name}_PANIC=$(head -2 "$SNAP/panic/$name.txt" | tr '\n' ' ')"
}

BASE_RC=$(run_leg)
say "BASE_RC=$BASE_RC"
say "BASE_FAILED=$(grep -c 'FAILED' "$OUT") BASE_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "BASE_COMPILE_ERRORS=$(compile_errors)"
if [ "$BASE_RC" != 0 ]; then
  say "BASE_NOT_GREEN=1 skipping flip suite"
  tail -25 "$OUT" >> "$LOG"
  say "FLIP_DONE=$(date -u +%FT%TZ)"
  exit 1
fi

for name in $(python3 "$MUT" names "$GROUP"); do
  expect=$(python3 "$MUT" expect "$name" | cut -d' ' -f3-)
  python3 "$MUT" apply "$name" >> "$LOG" 2>&1
  applied=$?
  if [ "$applied" != 0 ]; then
    say "FLIP_$name APPLIED=0 anchor drifted, this group is incomplete"
    exit 2
  fi

  red=$(run_leg)
  errs=$(compile_errors)
  failed=$(grep -c '\.\.\. FAILED' "$OUT")
  hit=$(grep -F -c "$expect" "$OUT")
  say "FLIP_${name}_RC=$red COMPILE_ERRORS=$errs FAILED_LEGS=$failed LEG_HIT_LINES=$hit WANT=\"$expect\""
  say "FLIP_${name}_FAILED_NAMES=$(grep -E '\.\.\. FAILED$' "$OUT" | awk '{print $2}' | tr '\n' ' ')"
  leg_evidence "$name" "$expect"

  for f in $FILES; do cp "$SNAP/$(basename "$f")" "$f" || exit 3; done
  restored=1
  for f in $FILES; do cmp -s "$f" "$SNAP/$(basename "$f")" || restored=0; done
  if [ "$restored" = 1 ]; then
    say "FLIP_${name}_RESTORE_MATCH=1"
  else
    say "FLIP_${name}_RESTORE_MATCH=0"
  fi
done

git -C "$WT" diff -- $FILES > /tmp/mc-$GROUP-after.patch
say "RESTORED_PATCH_LINES=$(wc -l < /tmp/mc-$GROUP-after.patch | tr -d ' ') BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"
GREEN_RC=$(run_leg)
say "FLIP_GREEN_RC=$GREEN_RC"
say "GREEN_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "FLIP_DONE=$(date -u +%FT%TZ)"
[ "$GREEN_RC" = 0 ] || exit 1
