#!/bin/sh
# Flip proof for the two CSS families of the live objects surface: the header
# label box must fill its cell (31px), and the table container must not pin an
# explicit min-width (the reference reads min-width auto).
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui-2}"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui/objects}"

CELLS="$RUST_DIR/crates/front-app/assets/parity-cells.css"
STYLE="$RUST_DIR/crates/front-app/assets/style.css"

mkdir -p "$LOG_DIR"
SNAP_DIR="$(mktemp -d /tmp/frontui-objects2.XXXXXX)"
cp "$CELLS" "$SNAP_DIR/parity-cells.css"
cp "$STYLE" "$SNAP_DIR/style.css"

restore() {
    cp "$SNAP_DIR/parity-cells.css" "$CELLS"
    cp "$SNAP_DIR/style.css" "$STYLE"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

run_pins() {
    rc=0
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 1 -p nudge-front-app -- --test-threads=1 header_label_box_fills_the_reference_cell \
        > "$LOG_DIR/flip-label.log" 2>&1 || rc=1
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 1 -p nudge-front-app -- --test-threads=1 table_container_keeps_the_reference_min_width \
        > "$LOG_DIR/flip-minwidth.log" 2>&1 || rc=1
    return $rc
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=0
run_pins || BASE_RC=$?
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-label.log" "$LOG_DIR/flip-minwidth.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 pin the label box back to 32px"
python3 - "$CELLS" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = "  gap: var(--t-spacing-1);\n  height: 100%;"
assert src.count(old) == 1, src.count(old)
open(path, 'w').write(src.replace(old, "  gap: var(--t-spacing-1);\n  height: var(--t-spacing-8);"))
PY
C1_RC=0
run_pins || C1_RC=$?
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-label.log" "$LOG_DIR/flip-minwidth.log" || true
restore
cmp -s "$SNAP_DIR/parity-cells.css" "$CELLS" || fail "C1 restore"
C1_RESTORE_RC=0
run_pins || C1_RESTORE_RC=$?
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

echo "C2 pin the container min-width back"
python3 - "$STYLE" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = ".record-index .record-table { width: 100%; }"
assert src.count(old) == 1, src.count(old)
open(path, 'w').write(src.replace(old, ".record-index .record-table { width: 100%; min-width: var(--record-min-width); }"))
PY
C2_RC=0
run_pins || C2_RC=$?
echo "C2_RC=$C2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-label.log" "$LOG_DIR/flip-minwidth.log" || true
restore
cmp -s "$SNAP_DIR/style.css" "$STYLE" || fail "C2 restore"
C2_RESTORE_RC=0
run_pins || C2_RESTORE_RC=$?
echo "C2_RESTORE_RC=$C2_RESTORE_RC"
[ "$C2_RC" -ne 0 ] || fail "C2 must go red"
[ "$C2_RESTORE_RC" -eq 0 ] || fail "C2 restore must go green"

echo "C3 shrink the container to its columns instead of its track"
python3 - "$STYLE" <<'PY3'
import sys
path = sys.argv[1]
src = open(path).read()
old = ".record-index .record-table { width: 100%; }"
assert src.count(old) == 1, src.count(old)
open(path, 'w').write(src.replace(old, ".record-index .record-table { width: fit-content; }"))
PY3
C3_RC=0
run_pins || C3_RC=$?
echo "C3_RC=$C3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-label.log" "$LOG_DIR/flip-minwidth.log" || true
restore
cmp -s "$SNAP_DIR/style.css" "$STYLE" || fail "C3 restore"
C3_RESTORE_RC=0
run_pins || C3_RESTORE_RC=$?
echo "C3_RESTORE_RC=$C3_RESTORE_RC"
[ "$C3_RC" -ne 0 ] || fail "C3 must go red"
[ "$C3_RESTORE_RC" -eq 0 ] || fail "C3 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE every objects leg went red and restored green"
