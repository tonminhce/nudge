#!/bin/sh
# Flip suite for the metadata-plane upload gate: every mechanism that decides whether a caller reaches
# the uploader (the flag test, the scoped-application rule, the activation short-circuit, the enum
# literal adapter, the delegation itself, the null-data-node rule) is removed once, on its own, and
# must turn at least one leg red WITH that mechanism's assertion message in the panic.
#
# `ALLOW_RED_BASE=1` is set because one leg in this group is environment-bound on the ledger instrument's
# database: `core."signingKey"` there carries an envelope id the test state's key cannot open, so the
# accepted-caller assertion of the app-tarball pin fails for want of a signing key, not for want of a
# product change. A green baseline is therefore not available to this lane, so the evidence is the
# per-mutant panic location plus the assertion text, not the suite rc alone.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-op-extra-2026-12-04
MUT=$PDIR/flip_mutate_upload.py
SVC=$WT/rust/crates/server/src/metadata/api/service.rs
GROUP=${GROUP:-upload-gate}
TEST=${TEST:-"metadata::api::service::db_tests::the_upload metadata::api::service::db_tests::the_folder metadata::api::service::db_tests::a_workspace_still"}
FILES="$SVC"
SNAP=${SNAP:-/tmp/mc-$GROUP-snap}
LOG=${LOG:-/tmp/mc-$GROUP-flip.log}
OUT=/tmp/mc-$GROUP-test.out
DB=${DB:-postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity}

export NUDGE_TEST_DATABASE_URL="$DB"
export TEST_REDIS_URL=redis://127.0.0.1:6377
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6377
export NUDGE_REQUIRE_REDIS_TESTS=1
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$WT/rust/target}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "FLIP_START=$(date -u +%FT%TZ)"
say "GROUP=$GROUP TEST_FILTER=$TEST MUTANTS=$(python3 "$MUT" names "$GROUP" | tr '\n' ' ')"
say "TIP=$(git -C "$WT" rev-parse --short HEAD) WORKTREE_DIRTY=$(git -C "$WT" status --porcelain rust/crates | wc -l | tr -d ' ')"
say "ENV_DB=$(psql -qtA "$DB" -c 'select 1' 2>/dev/null | head -1) ENV_REDIS=$(redis-cli -p 6377 ping 2>/dev/null) FREE_KIB=$(vm_stat | awk '/Pages free/ {print int($3*4096/1024)}')"
mkdir -p "$SNAP" || exit 3
python3 "$MUT" selftest >> "$LOG" 2>&1
say "SELFTEST_RC=$?"
for f in $FILES; do cp "$f" "$SNAP/$(basename "$f")" || exit 3; done
python3 "$MUT" anchors >> "$LOG" 2>&1
say "ANCHOR_CENSUS_RC=$?"
git -C "$WT" diff -- $FILES > "$SNAP/baseline.patch" || exit 3
say "BASELINE_PATCH_LINES=$(wc -l < "$SNAP/baseline.patch" | tr -d ' ')"

run_leg() {
  # shellcheck disable=SC2086
  cargo test -j 2 -p nudge-server --lib -- $TEST > "$OUT" 2>&1
  echo "$?"
}

compile_errors() {
  grep -E '^error' "$OUT" | grep -vc 'error: test failed'
}

leg_evidence() {
  name=$1
  expect=$2
  mkdir -p "$SNAP/panic"
  grep -B 2 -A 10 'panicked at' "$OUT" > "$SNAP/panic/$name.txt"
  say "FLIP_${name}_PANIC_SITES=$(grep -oE 'src/metadata/api/service\.rs:[0-9]+' "$SNAP/panic/$name.txt" | sort -u | tr '\n' ' ')"
  say "FLIP_${name}_EXPECT_HITS=$(grep -F -c "$expect" "$SNAP/panic/$name.txt")"
}

BASE_RC=$(run_leg)
say "BASE_RC=$BASE_RC"
say "BASE_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "BASE_COMPILE_ERRORS=$(compile_errors)"
say "BASE_FAILED_NAMES=$(grep -E '\.\.\. FAILED$' "$OUT" | awk '{print $2}' | tr '\n' ' ')"
say "BASE_PANIC_SITES=$(grep -oE 'src/metadata/api/service\.rs:[0-9]+' "$OUT" | sort -u | tr '\n' ' ')"
if [ "$BASE_RC" != 0 ] && [ "${ALLOW_RED_BASE:-0}" != 1 ]; then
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
say "FLIP_GREEN_RC=$GREEN_RC BASE_RC=$BASE_RC"
say "GREEN_RESULT=$(grep -E '^test result:' "$OUT" | head -1)"
say "FLIP_DONE=$(date -u +%FT%TZ)"
[ "$GREEN_RC" = "$BASE_RC" ] || exit 1
