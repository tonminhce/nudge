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
HDL=$WT/rust/crates/server/src/metadata/api/handlers.rs
API=$WT/rust/crates/server/src/metadata/api.rs
CHS=$WT/rust/crates/server/src/routes/json_charset.rs
GROUP=${GROUP:-locations}
case "$GROUP" in
  content-type)
    TEST=the_bare_content_type
    FILES="$API $CHS"
    ;;
  root-fields)
    TEST=the_metadata_plane_keeps_the_roots
    FILES="$SEL $GQL"
    ;;
  type-ref)
    TEST=an_introspected_member_publishes_the_reference_type_reference
    FILES="$SEL"
    ;;
  check-user)
    TEST=check_user_exists_answers_absent_for_a_malformed_address
    FILES="$HDL"
    ;;
  auth-renew)
    TEST=the_renew_token_root
    FILES="$HDL"
    ;;
  auth-roots)
    TEST=the_auth_root_
    FILES="$HDL"
    ;;
  invitation-2fa)
    TEST="the_invitation_refusal the_auth_root_resend_workspace_invitation the_two_factor_stages"
    FILES="$HDL $API"
    ;;
  *)
    TEST=every_reference_located_metadata_error
    FILES="$SEL $GQL"
    ;;
esac
SNAP=${SNAP:-/tmp/mc-$GROUP-snap}
LOG=${LOG:-/tmp/mc-$GROUP-flip.log}
OUT=/tmp/mc-$GROUP-test.out

# The one Postgres this repository uses (AGENTS.md): the infra-db-1 container on :5432, and the
# only lane-writable name on it. rust/tools/pg-shared.sh owns the URL, so it is sourced rather than
# retyped. A per-lane runtime-generated name is what let 113 databases accumulate on this server.
. "$WT/rust/tools/pg-shared.sh"
export NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-$(nudge_pg_url nudge_ui_parity)}
export TEST_REDIS_URL=${TEST_REDIS_URL:-redis://127.0.0.1:6379/9}
export TEST_METADATA_REDIS_URL=${TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6379/10}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WT/rust/target}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "FLIP_START=$(date -u +%FT%TZ)"
say "GROUP=$GROUP TEST_FILTER=$TEST MUTANTS=$(python3 "$MUT" names "$GROUP" | tr '\n' ' ')"
say "FLIP_FILES=$(for f in $FILES; do basename "$f"; done | tr '\n' ' ')"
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
  # A leg count above one is only readable when the names are in the marker file: the evidence
  # capture keeps eight lines per panic, which is not enough to list two panicking tests.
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
say "RESTORED_DIFF_LINES=$(wc -l < /tmp/mc-$GROUP-after.patch | awk -v b="$SNAP/baseline.patch" '
  {n=$1} END{system("wc -l < " b " | tr -d \" \"")}' 2>/dev/null | tail -1)"
say "RESTORED_PATCH_LINES=$(wc -l < /tmp/mc-$GROUP-after.patch | tr -d ' ') BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"
GREEN_RC=$(run_leg)
say "FLIP_GREEN_RC=$GREEN_RC"
say "GREEN_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "FLIP_DONE=$(date -u +%FT%TZ)"
[ "$GREEN_RC" = 0 ] || exit 1
