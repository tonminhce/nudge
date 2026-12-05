#!/bin/sh
# Flip proof for the add-column icon: the reference's icon measures 16x16 and the
# port's collapsed to width 0 because both the span and its svg are shrinkable
# flex items.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui-2}"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui/objects}"
CSS="$RUST_DIR/crates/front-app/assets/record-table.css"

mkdir -p "$LOG_DIR"
SNAP_DIR="$(mktemp -d /tmp/frontui-objects.XXXXXX)"
cp "$CSS" "$SNAP_DIR/record-table.css"

restore() {
    cp "$SNAP_DIR/record-table.css" "$CSS"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

run_pin() {
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 add_column_icon_keeps_the_reference_size \
        > "$LOG_DIR/flip-pin.log" 2>&1
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=0
run_pin || BASE_RC=$?
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-pin.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 let the icon shrink again"
python3 - "$CSS" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
for block in (
    ".record-column-add-icon {\n  display: inline-flex;\n  flex: none;\n",
    ".record-column-add-icon svg {\n  display: block;\n  flex: none;\n",
):
    assert src.count(block) == 1, (block, src.count(block))
    src = src.replace(block, block.replace("  flex: none;\n", ""))
open(path, 'w').write(src)
PY
C1_RC=0
run_pin || C1_RC=$?
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-pin.log" || true
restore
cmp -s "$SNAP_DIR/record-table.css" "$CSS" || fail "C1 restore"
C1_RESTORE_RC=0
run_pin || C1_RESTORE_RC=$?
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE the add-column icon leg went red and restored green"
