#!/bin/sh
# Flip suite for the /metadata error-location pins: every mechanism that produces a reference
# location is removed once, on its own, and must turn the pin red.
#
# A flip that leaves the pin green means the mechanism is dead code or the pin does not actually
# read it, so each row records WHICH document failed, not only that something failed. Restores
# are compared byte-for-byte against a snapshot taken before the first edit.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-errors-aa-2026-12-04
MUT=$PDIR/flip_mutate.py
SEL=$WT/rust/crates/server/src/metadata/api/selection.rs
GQL=$WT/rust/crates/server/src/metadata/api/graphql.rs
GROUP=${GROUP:-locations}
if [ "$GROUP" = root-fields ]; then
  TEST=the_metadata_plane_keeps_the_roots
else
  TEST=every_reference_located_metadata_error
fi
SNAP=${SNAP:-/tmp/mc-$GROUP-snap}
LOG=${LOG:-/tmp/mc-$GROUP-flip.log}
OUT=/tmp/mc-$GROUP-test.out

export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}
export NUDGE_TEST_DATABASE_URL='postgres://postgres:postgres@127.0.0.1:5444/nudge_aa310_flip'
export TEST_REDIS_URL='redis://127.0.0.1:6391/14'
export TEST_METADATA_REDIS_URL='redis://127.0.0.1:6380/15'

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "FLIP_START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD) WORKTREE_DIRTY=$(git -C "$WT" status --porcelain rust/crates | wc -l | tr -d ' ')"
mkdir -p "$SNAP" || exit 3
cp "$SEL" "$SNAP/selection.rs" || exit 3
cp "$GQL" "$SNAP/graphql.rs" || exit 3
python3 "$MUT" anchors >> "$LOG" 2>&1
say "ANCHOR_CENSUS_RC=$?"
git -C "$WT" diff -- rust/crates/server/src/metadata/api/selection.rs \
  rust/crates/server/src/metadata/api/graphql.rs > "$SNAP/baseline.patch" || exit 3
say "BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"

run_leg() {
  cargo test -j 2 -p nudge-server --lib "$TEST" > "$OUT" 2>&1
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
  leg_evidence "$name" "$expect"

  cp "$SNAP/selection.rs" "$SEL"
  cp "$SNAP/graphql.rs" "$GQL"
  if cmp -s "$SEL" "$SNAP/selection.rs" && cmp -s "$GQL" "$SNAP/graphql.rs"; then
    say "FLIP_${name}_RESTORE_MATCH=1"
  else
    say "FLIP_${name}_RESTORE_MATCH=0"
  fi
done

git -C "$WT" diff -- rust/crates/server/src/metadata/api/selection.rs \
  rust/crates/server/src/metadata/api/graphql.rs > /tmp/mc-$GROUP-after.patch
say "RESTORED_DIFF_LINES=$(wc -l < /tmp/mc-$GROUP-after.patch | awk -v b="$SNAP/baseline.patch" '
  {n=$1} END{system("wc -l < " b " | tr -d \" \"")}' 2>/dev/null | tail -1)"
say "RESTORED_PATCH_LINES=$(wc -l < /tmp/mc-$GROUP-after.patch | tr -d ' ') BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"
GREEN_RC=$(run_leg)
say "FLIP_GREEN_RC=$GREEN_RC"
say "GREEN_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "FLIP_DONE=$(date -u +%FT%TZ)"
[ "$GREEN_RC" = 0 ] || exit 1
