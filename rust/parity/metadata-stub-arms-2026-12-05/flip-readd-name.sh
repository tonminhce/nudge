#!/usr/bin/env bash
# Proves the public/auth root-name split pin is not vacuous in EITHER direction.
#
# Adding one of the two guarded names back to PUBLIC_AUTH_ROOT_FIELDS must turn
# the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them red (the reference answers an
# unauthenticated caller of those roots with UNAUTHENTICATED "Token invalid."), and dropping one of
# the four kept-public names must turn it red too (those reach their resolver with no credential). A
# mutant that leaves the pin green means the assertion only restates the list rather than testing it.
#
# Every leg must print a real `test result:` line; a leg without one is an environment event and the
# script says so with NO_TEST_RESULT_LINE=1 rather than reporting a green or a red.
set -uo pipefail
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
SRC="$WT/rust/crates/server/src/metadata/api/handlers.rs"
MUTATE="$WT/rust/parity/metadata-stub-arms-2026-12-05/readd_name_mutate.py"
PIN="the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them"
LOG="$WT/rust/parity/metadata-stub-arms-2026-12-05/logs-readd-name-flip.log"
SNAP="/tmp/mc-readd-name-snapshot.rs"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$WT/rust/target}"
cd "$WT/rust" || exit 2

: > "$LOG"
cp "$SRC" "$SNAP"
echo "FLIP_START=$(date -u +%FT%TZ) TARGET=$CARGO_TARGET_DIR" | tee -a "$LOG"

cargo test -p nudge-server "$PIN" > "$LOG.base" 2>&1
echo "BASE_RC=$?" | tee -a "$LOG"
grep -E "^test result:" "$LOG.base" | sed 's/^/BASE_RESULT=/' | tee -a "$LOG"
grep -c '^error' "$LOG.base" | sed 's/^/BASE_COMPILE_ERRORS=/' | tee -a "$LOG"
if ! grep -q "^test result: ok" "$LOG.base"; then
    echo "BASE_NOT_GREEN=1" | tee -a "$LOG"
    cp "$SNAP" "$SRC"
    exit 1
fi

for name in $(python3 "$MUTATE" names); do
    want=$(python3 "$MUTATE" want "$name" | cut -d' ' -f3-)
    python3 "$MUTATE" apply "$name" >> "$LOG" 2>&1
    if [ $? -ne 0 ]; then
        echo "APPLY_FAILED=$name" | tee -a "$LOG"
        cp "$SNAP" "$SRC"
        exit 3
    fi
    cargo test -p nudge-server "$PIN" > "$LOG.flip" 2>&1
    rc=$?
    ce=$(grep '^error' "$LOG.flip" | grep -vc '^error: test failed')
    hits=$(grep -cF "$want" "$LOG.flip")
    result=$(grep -E "^test result:" "$LOG.flip" | head -1)
    echo "FLIP_${name}_RC=$rc COMPILE_ERRORS=$ce WANT_HITS=$hits RESULT=${result:-<none>}" | tee -a "$LOG"
    [ -z "$result" ] && echo "FLIP_${name}_NO_TEST_RESULT_LINE=1" | tee -a "$LOG"
    grep -A3 "panicked at" "$LOG.flip" | head -6 | sed "s/^/FLIP_${name}_PANIC=/" | tee -a "$LOG"
    # Restore from the snapshot ONLY. Running the instrument's `undo` afterwards would edit the
    # already-restored file again, and that is what stranded `drop-sign-up-in-workspace-from-public`
    # in the tree on the first pass: `undo` deleted the line a second time, so the restore leg that
    # followed measured a mutated product file.
    cp "$SNAP" "$SRC"
    if diff -q "$SNAP" "$SRC" > /dev/null; then
        echo "RESTORE_MATCH=1 $name" | tee -a "$LOG"
    else
        echo "RESTORE_MATCH=0 $name ABORT=restore_leg_would_not_be_a_verdict" | tee -a "$LOG"
        exit 4
    fi
    cargo test -p nudge-server "$PIN" > "$LOG.restore" 2>&1
    echo "RESTORE_${name}_RC=$? RESULT=$(grep -E '^test result:' "$LOG.restore" | head -1)" | tee -a "$LOG"
done

diff -q "$SNAP" "$SRC" > /dev/null && echo "WORKTREE_CLEAN=1" | tee -a "$LOG" || echo "WORKTREE_CLEAN=0" | tee -a "$LOG"
echo "FLIP_DONE=$(date -u +%FT%TZ)" | tee -a "$LOG"
grep -E "^(FLIP_|BASE_|RESTORE_|WORKTREE_CLEAN|APPLY_FAILED)" "$LOG" | grep -v PANIC
