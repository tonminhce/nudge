#!/bin/sh
# Flip proof for #216(c) the add-column popover's roving focus and #216(d) the route-addressed panel.
set -eu
REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
INDEX_SRC="$REPO/rust/crates/front-app/src/record_index.rs"
PANEL_SRC="$REPO/rust/crates/front-app/src/side_panel.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"
SNAP_DIR="$(mktemp -d /tmp/ui-parity-216flip.XXXXXX)"
cp "$INDEX_SRC" "$SNAP_DIR/record_index.rs"
cp "$PANEL_SRC" "$SNAP_DIR/side_panel.rs"
restore() { cp "$SNAP_DIR/record_index.rs" "$INDEX_SRC"; cp "$SNAP_DIR/side_panel.rs" "$PANEL_SRC"; }
fail() { echo "FLIP_FAILED $1"; restore; exit 1; }
run() {
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$1" > "$LOG_DIR/flip-216-$2.log" 2>&1
    echo "$?"
}
cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 add_column_popup > "$LOG_DIR/flip-216-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-216-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "U1 drop the arrow-key handoff from the search field"
python3 - "$INDEX_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '                        "ArrowDown" => Some(0),\n'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, ''))
PY
U1_RC=$(run the_add_column_popup_moves_the_focus_into_its_option_list U1 || echo $?)
echo "U1_RC=$U1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-216-U1.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$INDEX_SRC" || fail "U1 restore"
U1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 add_column_popup > "$LOG_DIR/flip-216-U1-restore.log" 2>&1 && echo 0 || echo $?)
echo "U1_RESTORE_RC=$U1_RESTORE_RC"
[ "$U1_RC" -ne 0 ] || fail "U1 must go red"
[ "$U1_RESTORE_RC" -eq 0 ] || fail "U1 restore must go green"

echo "U2 take every option out of the roving tab order"
python3 - "$INDEX_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '            tabindex=move || if focused.get_untracked() == index { "0" } else { "-1" }\n'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, '            tabindex="-1"\n'))
PY
U2_RC=$(run the_add_column_popup_moves_the_focus_into_its_option_list U2 || echo $?)
echo "U2_RC=$U2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-216-U2.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$INDEX_SRC" || fail "U2 restore"
U2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 add_column_popup > "$LOG_DIR/flip-216-U2-restore.log" 2>&1 && echo 0 || echo $?)
echo "U2_RESTORE_RC=$U2_RESTORE_RC"
[ "$U2_RC" -ne 0 ] || fail "U2 must go red"
[ "$U2_RESTORE_RC" -eq 0 ] || fail "U2 restore must go green"

echo "U3 bring the overlay query form back"
python3 - "$PANEL_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '''    fn route(&self) -> String {
        format!("/objects/{}/{}", self.plural, self.id)
    }'''
new = '''    fn route(&self) -> String {
        format!("/objects/{}/{}", self.plural, self.id)
    }

    fn parse_panel_overlay(search: &str) -> Option<String> {
        search.split('&').find_map(|part| part.strip_prefix("panel="))
    }'''
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
U3_RC=$(run the_side_panel_is_addressed_by_the_record_route U3 || echo $?)
echo "U3_RC=$U3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-216-U3.log" || true
restore
cmp -s "$SNAP_DIR/side_panel.rs" "$PANEL_SRC" || fail "U3 restore"
U3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_side_panel_is_addressed > "$LOG_DIR/flip-216-U3-restore.log" 2>&1 && echo 0 || echo $?)
echo "U3_RESTORE_RC=$U3_RESTORE_RC"
[ "$U3_RC" -ne 0 ] || fail "U3 must go red"
[ "$U3_RESTORE_RC" -eq 0 ] || fail "U3 restore must go green"
rm -rf "$SNAP_DIR"
echo "FLIP_DONE all three legs went red and restored green"
