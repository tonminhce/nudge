#!/bin/sh
# Flip proof for the empty-grid column-header pin.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
RUST_SRC="$REPO/rust/crates/front-app/src/record_index.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"

SNAP_DIR="$(mktemp -d /tmp/ui-parity-emptyflip.XXXXXX)"
BASE_RUST="$SNAP_DIR/record_index.rs"
cp "$RUST_SRC" "$BASE_RUST"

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
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 empty_grid \
    > "$LOG_DIR/flip-empty-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-empty-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "E1 drop the column header row from the empty grid"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """            <Show when=move || view_type == RecordViewType::Table && !table_state.columns.get().is_empty()>
                {move || record_table_head(table_state, all_visible_selected, on_select_all, column_drag_state, column_menu, add_column)}
            </Show>
"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, ''))
PY
E1_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 empty_grid \
    > "$LOG_DIR/flip-empty-E1.log" 2>&1 && echo 0 || echo $?)
echo "E1_RC=$E1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-empty-E1.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "E1 restore"
E1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 empty_grid \
    > "$LOG_DIR/flip-empty-E1-restore.log" 2>&1 && echo 0 || echo $?)
echo "E1_RESTORE_RC=$E1_RESTORE_RC"
[ "$E1_RC" -ne 0 ] || fail "E1 must go red"
[ "$E1_RESTORE_RC" -eq 0 ] || fail "E1 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE the empty-grid leg went red and restored green"
