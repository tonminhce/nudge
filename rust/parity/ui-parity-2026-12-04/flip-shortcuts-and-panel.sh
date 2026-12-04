#!/bin/sh
# Flip proof for the keyboard-shortcuts dialog and the side-panel overlay route.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
HOTKEYS_SRC="$REPO/rust/crates/front-app/src/hotkeys.rs"
PANEL_SRC="$REPO/rust/crates/front-app/src/side_panel.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"

SNAP_DIR="$(mktemp -d /tmp/ui-parity-shortcutflip.XXXXXX)"
cp "$HOTKEYS_SRC" "$SNAP_DIR/hotkeys.rs"
cp "$PANEL_SRC" "$SNAP_DIR/side_panel.rs"

restore() {
    cp "$SNAP_DIR/hotkeys.rs" "$HOTKEYS_SRC"
    cp "$SNAP_DIR/side_panel.rs" "$PANEL_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

run() {
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$1" \
        > "$LOG_DIR/flip-shortcut-$2.log" 2>&1
    echo "$?"
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 shortcuts_dialog \
    > "$LOG_DIR/flip-shortcut-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-shortcut-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "S1 drop the shortcut dialog close control"
python3 - "$HOTKEYS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """            close=Callback::new(move |_| on_open_change.run(false))
            close_label="Close keyboard shortcuts"
"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, ''))
PY
S1_RC=$(run the_shortcuts_dialog_renders_the_reference_groups_and_close_control S1 || echo $?)
echo "S1_RC=$S1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-shortcut-S1.log" || true
restore
cmp -s "$SNAP_DIR/hotkeys.rs" "$HOTKEYS_SRC" || fail "S1 restore"
S1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 shortcuts_dialog \
    > "$LOG_DIR/flip-shortcut-S1-restore.log" 2>&1 && echo 0 || echo $?)
echo "S1_RESTORE_RC=$S1_RESTORE_RC"
[ "$S1_RC" -ne 0 ] || fail "S1 must go red"
[ "$S1_RESTORE_RC" -eq 0 ] || fail "S1 restore must go green"

echo "S2 drop a shortcut group from the dialog"
python3 - "$HOTKEYS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """    ShortcutGroup {
        title: "General",
        rows: &[("Open command menu", "⌘K"), ("Keyboard shortcuts", "⇧/")],
    },
"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, ''))
PY
S2_RC=$(run the_shortcuts_dialog_renders_the_reference_groups_and_close_control S2 || echo $?)
echo "S2_RC=$S2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-shortcut-S2.log" || true
restore
cmp -s "$SNAP_DIR/hotkeys.rs" "$HOTKEYS_SRC" || fail "S2 restore"
S2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 shortcuts_dialog \
    > "$LOG_DIR/flip-shortcut-S2-restore.log" 2>&1 && echo 0 || echo $?)
echo "S2_RESTORE_RC=$S2_RESTORE_RC"
[ "$S2_RC" -ne 0 ] || fail "S2 must go red"
[ "$S2_RESTORE_RC" -eq 0 ] || fail "S2 restore must go green"

echo "S3 stop encoding the panel query"
python3 - "$PANEL_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """pub fn panel_overlay_route(list_route: &str, record_route: &str) -> String {
    format!("{list_route}?panel={}", encode_panel_path(record_route))
}"""
new = """pub fn panel_overlay_route(list_route: &str, record_route: &str) -> String {
    format!("{list_route}")
}"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
S3_RC=$(run the_panel_opens_as_an_overlay_query_on_the_list_route S3 || echo $?)
echo "S3_RC=$S3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-shortcut-S3.log" || true
restore
cmp -s "$SNAP_DIR/side_panel.rs" "$PANEL_SRC" || fail "S3 restore"
S3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_panel_opens \
    > "$LOG_DIR/flip-shortcut-S3-restore.log" 2>&1 && echo 0 || echo $?)
echo "S3_RESTORE_RC=$S3_RESTORE_RC"
[ "$S3_RC" -ne 0 ] || fail "S3 must go red"
[ "$S3_RESTORE_RC" -eq 0 ] || fail "S3 restore must go green"

echo "S4 stop dropping the panel query when the panel closes"
python3 - "$PANEL_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = """        .filter(|part| !part.starts_with("panel="))"""
new = """        .filter(|_part| true)"""
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
S4_RC=$(run the_panel_opens_as_an_overlay_query_on_the_list_route S4 || echo $?)
echo "S4_RC=$S4_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-shortcut-S4.log" || true
restore
cmp -s "$SNAP_DIR/side_panel.rs" "$PANEL_SRC" || fail "S4 restore"
S4_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_panel_opens \
    > "$LOG_DIR/flip-shortcut-S4-restore.log" 2>&1 && echo 0 || echo $?)
echo "S4_RESTORE_RC=$S4_RESTORE_RC"
[ "$S4_RC" -ne 0 ] || fail "S4 must go red"
[ "$S4_RESTORE_RC" -eq 0 ] || fail "S4 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE all four legs went red and restored green"
