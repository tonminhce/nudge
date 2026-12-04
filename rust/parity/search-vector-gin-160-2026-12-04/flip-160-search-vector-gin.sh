#!/bin/sh
set -u

ROOT=$(git rev-parse --show-toplevel)
CAP="rust/parity/search-vector-gin-160-2026-12-04"
SRC="$ROOT/rust/crates/server/src/metadata/api/service.rs"
CORRUPT="$ROOT/$CAP/corrupt.py"
LOG=/tmp/mc-flip-160.log
BK=/tmp/mc-flip-160-backup
FILTER=search_vector
THRESHOLD=8000000

export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/nudge-target-meta-converge}"
export NUDGE_TEST_DATABASE_URL='postgres://postgres:postgres@127.0.0.1:5444/nudge_mc160_flip'
export TEST_REDIS_URL='redis://127.0.0.1:6391/12'
export TEST_METADATA_REDIS_URL='redis://127.0.0.1:6380/13'

command -v cargo createdb redis-cli python3 >/dev/null 2>&1 || exit 3

mkdir -p "$BK"
cp "$SRC" "$BK/service.rs"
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
    (cd "$ROOT/rust" && cargo test -j 2 -p nudge-server --lib -- "$FILTER") > "/tmp/mc-flip-160-$tag.log" 2>&1
    rc=$?
    cat "/tmp/mc-flip-160-$tag.log" >> "$LOG"
    compile=$(grep -cE "^error\[E|could not compile" "/tmp/mc-flip-160-$tag.log")
    results=$(grep -c "^test result:" "/tmp/mc-flip-160-$tag.log")
    failed=$(grep -c "\.\.\. FAILED" "/tmp/mc-flip-160-$tag.log")
    echo "LEG[$tag] rc=$rc compile_error_lines=$compile test_result_lines=$results failed_lines=$failed" >> "$LOG"
    return $rc
}

restore() {
    tag=$1
    cp "$BK/service.rs" "$SRC"
    delta=$(diff "$BK/service.rs" "$SRC" | grep -c "^[<>]")
    echo "RESTORED_DIFF_LINES[$tag]=$delta" >> "$LOG"
}

PGHOST=127.0.0.1 PGPORT=5444 dropdb --if-exists nudge_mc160_flip >> "$LOG" 2>&1
PGHOST=127.0.0.1 PGPORT=5444 createdb nudge_mc160_flip >> "$LOG" 2>&1
echo "CREATEDB_RC=$?" >> "$LOG"
echo "DB_READY=$(pg_isready -h 127.0.0.1 -p 5444 -q; echo $?)" >> "$LOG"
echo "REDIS_6391=$(redis-cli -h 127.0.0.1 -p 6391 ping) REDIS_6380=$(redis-cli -h 127.0.0.1 -p 6380 ping)" >> "$LOG"

leg pre-green
echo "PRE_GREEN_RC=$?" >> "$LOG"

for f in f1 f2 f3 f4 f5; do
    python3 "$CORRUPT" "$f" "$SRC" >> "$LOG" 2>&1
    echo "CORRUPT_${f}_RC=$?" >> "$LOG"
    leg "$f-red"
    echo "FLIP_RED_RC[$f]=$?" >> "$LOG"
    echo "RED_LEG_COMPILE_ERRORS[$f]=$(grep -cE '^error\[E|could not compile' /tmp/mc-flip-160-$f-red.log)" >> "$LOG"
    echo "RED_LEG_FAILED_TESTS[$f]=$(grep -c '\.\.\. FAILED' /tmp/mc-flip-160-$f-red.log)" >> "$LOG"
    echo "RED_LEG_RESULT_LINES[$f]=$(grep '^test result:' /tmp/mc-flip-160-$f-red.log | tr '\n' ';')" >> "$LOG"
    restore "$f"
    leg "$f-green"
    echo "FLIP_GREEN_RC[$f]=$?" >> "$LOG"
done

leg final-green
echo "FINAL_GREEN_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo fmt --all --check) >> "$LOG" 2>&1
echo "FMT_CHECK_RC=$?" >> "$LOG"

disk_gate
(cd "$ROOT/rust" && cargo clippy -j 2 -p nudge-server --lib) > /tmp/mc-flip-160-clippy.log 2>&1
echo "CLIPPY_RC=$?" >> "$LOG"
echo "CLIPPY_WARNING_LINES=$(grep -c '^warning' /tmp/mc-flip-160-clippy.log)" >> "$LOG"

echo "SRC_LINES_AFTER=$(wc -l < "$SRC")" >> "$LOG"
echo "GIT_STATUS_AFTER=$(git -C "$ROOT" status --short | tr '\n' ';')" >> "$LOG"
echo "FLIP_DONE=$(stamp)" >> "$LOG"
