#!/bin/sh
set -u

ROOT=$(git rev-parse --show-toplevel)
CAP="rust/parity/possible-types-304a-2026-12-04"
SRC="$ROOT/rust/crates/server/src/metadata/api/selection.rs"
CORRUPT="$ROOT/$CAP/corrupt.py"
LOG=/tmp/mc-flip-304a.log
BK=/tmp/mc-flip-304a-backup
FILTER=a_declared_union_answers
THRESHOLD=8000000

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}"

command -v cargo python3 >/dev/null 2>&1 || exit 3

mkdir -p "$BK"
cp "$SRC" "$BK/selection.rs"
: > "$LOG"

stamp() {
    date -u +%Y-%m-%dT%H:%M:%SZ
}

disk_gate() {
    avail=$(/bin/df -k /System/Volumes/Data | awk 'NR==2 {print $4}')
    echo "DISK avail=${avail}KiB at=$(stamp)" >> "$LOG"
    if [ "$avail" -lt "$THRESHOLD" ]; then
        echo "DISK_BLOCKED=$avail at=$(stamp)" >> "$LOG"
        exit 4
    fi
}

leg() {
    tag=$1
    disk_gate
    (cd "$ROOT/rust" && cargo test -j 2 -p nudge-server --lib -- "$FILTER") > "/tmp/mc-flip-304a-$tag.log" 2>&1
    rc=$?
    cat "/tmp/mc-flip-304a-$tag.log" >> "$LOG"
    compile=$(grep -cE "^error\[E|could not compile" "/tmp/mc-flip-304a-$tag.log")
    results=$(grep -c "^test result:" "/tmp/mc-flip-304a-$tag.log")
    failed=$(grep -c "\.\.\. FAILED" "/tmp/mc-flip-304a-$tag.log")
    echo "LEG[$tag] rc=$rc compile_error_lines=$compile test_result_lines=$results failed_lines=$failed" >> "$LOG"
    return $rc
}

restore() {
    cp "$BK/selection.rs" "$SRC"
    delta=$(diff "$BK/selection.rs" "$SRC" | grep -c "^[<>]")
    echo "RESTORED_DIFF_LINES=$delta" >> "$LOG"
}

leg pre-green
echo "PRE_GREEN_RC=$?" >> "$LOG"

for f in f1 f2 f3 f4 f5; do
    python3 "$CORRUPT" "$f" "$SRC" >> "$LOG" 2>&1
    echo "CORRUPT_${f}_RC=$?" >> "$LOG"
    leg "$f-red"
    echo "FLIP_RED_RC[$f]=$?" >> "$LOG"
    echo "RED_LEG_COMPILE_ERRORS[$f]=$(grep -cE '^error\[E|could not compile' /tmp/mc-flip-304a-$f-red.log)" >> "$LOG"
    echo "RED_LEG_FAILED_TESTS[$f]=$(grep -c '\.\.\. FAILED' /tmp/mc-flip-304a-$f-red.log)" >> "$LOG"
    echo "RED_LEG_ASSERT_SITES[$f]=$(grep -oE 'selection\.rs:[0-9]+:[0-9]+' /tmp/mc-flip-304a-$f-red.log | head -3 | tr '\n' ';')" >> "$LOG"
    restore
    leg "$f-green"
    echo "FLIP_GREEN_RC[$f]=$?" >> "$LOG"
done

leg final-green
echo "FINAL_GREEN_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo fmt --all --check) >> "$LOG" 2>&1
echo "FMT_CHECK_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo clippy -j 2 -p nudge-server --lib -- -D warnings) > /tmp/mc-flip-304a-clippy.log 2>&1
echo "CLIPPY_DW_RC=$?" >> "$LOG"
echo "CLIPPY_DW_ERROR_LINES=$(grep -c '^error' /tmp/mc-flip-304a-clippy.log)" >> "$LOG"
echo "CLIPPY_DW_WARNING_LINES=$(grep -c '^warning' /tmp/mc-flip-304a-clippy.log)" >> "$LOG"

echo "SRC_LINES_AFTER=$(wc -l < "$SRC")" >> "$LOG"
echo "GIT_STATUS_AFTER=$(git -C "$ROOT" status --short | tr '\n' ';')" >> "$LOG"
echo "FLIP_DONE=$(stamp)" >> "$LOG"
