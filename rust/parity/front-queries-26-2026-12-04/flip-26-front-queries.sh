#!/bin/sh
set -u

ROOT=$(git rev-parse --show-toplevel)
CAP="rust/parity/front-queries-26-2026-12-04"
SEL="$ROOT/rust/crates/server/src/metadata/api/selection.rs"
INV="$ROOT/$CAP/frontend-metadata-queries.json"
CORRUPT="$ROOT/$CAP/corrupt.py"
LOG=/tmp/mc-flip-26.log
BK=/tmp/mc-flip-26-backup
FILTER=every_metadata_query_the_frontend
THRESHOLD=8000000

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}"

command -v cargo >/dev/null 2>&1 || exit 3
command -v python3 >/dev/null 2>&1 || exit 3

mkdir -p "$BK"
cp "$SEL" "$BK/selection.rs"
cp "$INV" "$BK/frontend-metadata-queries.json"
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
    (cd "$ROOT/rust" && cargo test -j 2 -p nudge-server --lib -- "$FILTER") > "/tmp/mc-flip-26-$tag.log" 2>&1
    rc=$?
    cat "/tmp/mc-flip-26-$tag.log" >> "$LOG"
    compile=$(grep -cE "^error\[E|could not compile" "/tmp/mc-flip-26-$tag.log")
    results=$(grep -c "^test result:" "/tmp/mc-flip-26-$tag.log")
    failed=$(grep -c "\.\.\. FAILED" "/tmp/mc-flip-26-$tag.log")
    echo "LEG[$tag] rc=$rc compile_error_lines=$compile test_result_lines=$results failed_lines=$failed" >> "$LOG"
    return $rc
}

restore() {
    tag=$1
    cp "$BK/selection.rs" "$SEL"
    cp "$BK/frontend-metadata-queries.json" "$INV"
    sel=$(diff "$BK/selection.rs" "$SEL" | grep -c "^[<>]")
    json=$(diff "$BK/frontend-metadata-queries.json" "$INV" | grep -c "^[<>]")
    echo "RESTORED_DIFF_LINES[$tag]=$((sel + json))" >> "$LOG"
}

leg pre-green
echo "PRE_GREEN_RC=$?" >> "$LOG"

for f in f1 f2 f3 f4 f5; do
    python3 "$CORRUPT" "$f" "$SEL" "$INV" >> "$LOG" 2>&1
    echo "CORRUPT_${f}_RC=$?" >> "$LOG"
    leg "$f-red"
    echo "FLIP_RED_RC[$f]=$?" >> "$LOG"
    echo "RED_LEG_COMPILE_ERRORS[$f]=$(grep -cE '^error\[E|could not compile' /tmp/mc-flip-26-$f-red.log)" >> "$LOG"
    echo "RED_LEG_FAILED_TESTS[$f]=$(grep -c '\.\.\. FAILED' /tmp/mc-flip-26-$f-red.log)" >> "$LOG"
    restore "$f"
    leg "$f-green"
    echo "FLIP_GREEN_RC[$f]=$?" >> "$LOG"
done

leg final-green
echo "FINAL_GREEN_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo fmt --check) >> "$LOG" 2>&1
echo "FMT_CHECK_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo clippy -j 2 --workspace --all-targets) > /tmp/mc-flip-26-clippy.log 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"
echo "CLIPPY_WARNING_LINES=$(grep -c '^warning' /tmp/mc-flip-26-clippy.log)" >> "$LOG"

echo "SEL_LINES_AFTER=$(wc -l < "$SEL")" >> "$LOG"
echo "INV_MD5_AFTER=$(md5 -q "$INV")" >> "$LOG"
echo "FLIP_DONE=$(stamp)" >> "$LOG"
