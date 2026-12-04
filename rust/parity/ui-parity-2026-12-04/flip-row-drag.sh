#!/bin/sh
# Flip proof for the #221 record-row drag model pin.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
RUST_SRC="$REPO/rust/crates/front-app/src/record_index.rs"
CSS_SRC="$REPO/rust/crates/front-app/assets/record-table.css"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"

SNAP_DIR="$(mktemp -d /tmp/ui-parity-dragflip.XXXXXX)"
cp "$RUST_SRC" "$SNAP_DIR/record_index.rs"
cp "$CSS_SRC" "$SNAP_DIR/record-table.css"

restore() {
    cp "$SNAP_DIR/record_index.rs" "$RUST_SRC"
    cp "$SNAP_DIR/record-table.css" "$CSS_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

run() {
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$1" \
        > "$LOG_DIR/flip-drag-$2.log" 2>&1
    echo "$?"
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 dragged_row \
    > "$LOG_DIR/flip-drag-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-drag-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "D1 render the drag clone as a plain row"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '                    "record-table-row record-row-link record-table-row-clone"'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, '                    "record-table-row record-row-link"'))
PY
D1_RC=$(run a_dragged_row_leaves_a_dimmed_source_and_a_following_clone D1 || echo $?)
echo "D1_RC=$D1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-drag-D1.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$RUST_SRC" || fail "D1 restore"
D1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 dragged_row \
    > "$LOG_DIR/flip-drag-D1-restore.log" 2>&1 && echo 0 || echo $?)
echo "D1_RESTORE_RC=$D1_RESTORE_RC"
[ "$D1_RC" -ne 0 ] || fail "D1 must go red"
[ "$D1_RESTORE_RC" -eq 0 ] || fail "D1 restore must go green"

echo "D2 stop dimming the dragged source row"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '                    return format!("{base}; opacity: 0.3");'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, '                    return base;'))
PY
D2_RC=$(run a_dragged_row_leaves_a_dimmed_source_and_a_following_clone D2 || echo $?)
echo "D2_RC=$D2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-drag-D2.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$RUST_SRC" || fail "D2 restore"
D2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 dragged_row \
    > "$LOG_DIR/flip-drag-D2-restore.log" 2>&1 && echo 0 || echo $?)
echo "D2_RESTORE_RC=$D2_RESTORE_RC"
[ "$D2_RC" -ne 0 ] || fail "D2 must go red"
[ "$D2_RESTORE_RC" -eq 0 ] || fail "D2 restore must go green"

echo "D3 close the drop seam gap"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """        if index >= seam {
            ROW_DRAG_SEAM_GAP
        } else {
            0.0
        }"""
new = """        let _ = seam;
        0.0"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
D3_RC=$(run a_dragged_row_leaves_a_dimmed_source_and_a_following_clone D3 || echo $?)
echo "D3_RC=$D3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-drag-D3.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$RUST_SRC" || fail "D3 restore"
D3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 dragged_row \
    > "$LOG_DIR/flip-drag-D3-restore.log" 2>&1 && echo 0 || echo $?)
echo "D3_RESTORE_RC=$D3_RESTORE_RC"
[ "$D3_RC" -ne 0 ] || fail "D3 must go red"
[ "$D3_RESTORE_RC" -eq 0 ] || fail "D3 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE all three drag legs went red and restored green"
