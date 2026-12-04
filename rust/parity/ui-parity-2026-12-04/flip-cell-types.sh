#!/bin/sh
# Flip proof for the four cell-renderer pins (NUMERIC, POSITION, TS_VECTOR, RATING).
#
# Every leg corrupts the product code, runs ONE pinned test, and expects RED
# (rc 101). The script restores the byte-exact snapshot after every leg and
# proves the restore with cmp.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
RUST_SRC="$REPO/rust/crates/front-app/src/record_index.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"

SNAP_DIR="$(mktemp -d /tmp/ui-parity-cellflip.XXXXXX)"
BASE_RUST="$SNAP_DIR/record_index.rs"
cp "$RUST_SRC" "$BASE_RUST"

run_pin() {
    name="$1"
    log="$2"
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$name" \
        > "$LOG_DIR/flip-cell-$log.log" 2>&1
    echo "$?"
}

restore() {
    cp "$BASE_RUST" "$RUST_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 cell \
    > "$LOG_DIR/flip-cell-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-cell-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 clamp the rating slider to four stars"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '            aria-valuemax=rating.total.to_string()'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, '            aria-valuemax="4"'))
PY
C1_RC=$(run_pin a_rating_cell_renders_the_reference_star_slider C1 || echo $?)
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-cell-C1.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "C1 restore"
C1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 cell \
    > "$LOG_DIR/flip-cell-C1-restore.log" 2>&1 && echo 0 || echo $?)
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

echo "C2 render the numeric value in the cell"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '        "NUMERIC" | "POSITION" | "TS_VECTOR" => record_table_empty_cell(),'
new = ('        "NUMERIC" => view! { <span>{display_field_value(&field, &value)}</span> }.into_any(),\n'
       '        "POSITION" | "TS_VECTOR" => record_table_empty_cell(),')
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
C2_RC=$(run_pin a_numeric_cell_renders_the_reference_empty_display C2 || echo $?)
echo "C2_RC=$C2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-cell-C2.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "C2 restore"
C2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 cell \
    > "$LOG_DIR/flip-cell-C2-restore.log" 2>&1 && echo 0 || echo $?)
echo "C2_RESTORE_RC=$C2_RESTORE_RC"
[ "$C2_RC" -ne 0 ] || fail "C2 must go red"
[ "$C2_RESTORE_RC" -eq 0 ] || fail "C2 restore must go green"

echo "C3 render the position value in the cell"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '        "NUMERIC" | "POSITION" | "TS_VECTOR" => record_table_empty_cell(),'
new = ('        "NUMERIC" | "TS_VECTOR" => record_table_empty_cell(),\n'
       '        "POSITION" => view! { <span>{display_field_value(&field, &value)}</span> }.into_any(),')
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
C3_RC=$(run_pin a_position_cell_renders_the_reference_empty_display C3 || echo $?)
echo "C3_RC=$C3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-cell-C3.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "C3 restore"
C3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 cell \
    > "$LOG_DIR/flip-cell-C3-restore.log" 2>&1 && echo 0 || echo $?)
echo "C3_RESTORE_RC=$C3_RESTORE_RC"
[ "$C3_RC" -ne 0 ] || fail "C3 must go red"
[ "$C3_RESTORE_RC" -eq 0 ] || fail "C3 restore must go green"

echo "C4 render the search vector in the cell"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '        "NUMERIC" | "POSITION" | "TS_VECTOR" => record_table_empty_cell(),'
new = ('        "NUMERIC" | "POSITION" => record_table_empty_cell(),\n'
       '        "TS_VECTOR" => view! { <span>{display_field_value(&field, &value)}</span> }.into_any(),')
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
C4_RC=$(run_pin a_ts_vector_cell_renders_the_reference_empty_display C4 || echo $?)
echo "C4_RC=$C4_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-cell-C4.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "C4 restore"
C4_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 cell \
    > "$LOG_DIR/flip-cell-C4-restore.log" 2>&1 && echo 0 || echo $?)
echo "C4_RESTORE_RC=$C4_RESTORE_RC"
[ "$C4_RC" -ne 0 ] || fail "C4 must go red"
[ "$C4_RESTORE_RC" -eq 0 ] || fail "C4 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE all four cell legs went red and restored green"
