#!/bin/sh
# Flip proof for the settings hash addressing, the active-tab marker and the CSS batch.
set -eu
REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
SETTINGS_SRC="$REPO/rust/crates/front-app/src/settings.rs"
CHAT_CSS="$REPO/rust/crates/front-app/assets/chat.css"
DRAWER_CSS="$REPO/rust/crates/front-app/assets/drawer-tabs.css"
LEAF_CSS="$REPO/rust/crates/front-app/assets/settings-leaf.css"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"
SNAP_DIR="$(mktemp -d /tmp/ui-parity-setflip.XXXXXX)"
cp "$SETTINGS_SRC" "$SNAP_DIR/settings.rs"
cp "$CHAT_CSS" "$SNAP_DIR/chat.css"
cp "$DRAWER_CSS" "$SNAP_DIR/drawer-tabs.css"
cp "$LEAF_CSS" "$SNAP_DIR/settings-leaf.css"
restore() {
    cp "$SNAP_DIR/settings.rs" "$SETTINGS_SRC"
    cp "$SNAP_DIR/chat.css" "$CHAT_CSS"
    cp "$SNAP_DIR/drawer-tabs.css" "$DRAWER_CSS"
    cp "$SNAP_DIR/settings-leaf.css" "$LEAF_CSS"
}
fail() { echo "FLIP_FAILED $1"; restore; exit 1; }
run() {
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$1" > "$LOG_DIR/flip-settings-$2.log" 2>&1
    echo "$?"
}
cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 ai_tabs_are_hash > "$LOG_DIR/flip-settings-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-settings-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "T1 put the AI tabs back on path routes"
python3 - "$SETTINGS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '    ("MCP", "#mcp", None, false),'
new = '    ("MCP", "/settings/ai", None, false),'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
T1_RC=$(run the_ai_tabs_are_hash_addressed_like_the_reference T1 || echo $?)
echo "T1_RC=$T1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-settings-T1.log" || true
restore
cmp -s "$SNAP_DIR/settings.rs" "$SETTINGS_SRC" || fail "T1 restore"
T1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 ai_tabs_are_hash > "$LOG_DIR/flip-settings-T1-restore.log" 2>&1 && echo 0 || echo $?)
echo "T1_RESTORE_RC=$T1_RESTORE_RC"
[ "$T1_RC" -ne 0 ] || fail "T1 must go red"
[ "$T1_RESTORE_RC" -eq 0 ] || fail "T1 restore must go green"

echo "T2 drop the settings surface marker"
python3 - "$SETTINGS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '<div class="settings-page" data-page-surface="main">'
new = '<div class="settings-page">'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
T2_RC=$(run the_settings_page_emits_the_reference_surface_and_active_markers T2 || echo $?)
echo "T2_RC=$T2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-settings-T2.log" || true
restore
cmp -s "$SNAP_DIR/settings.rs" "$SETTINGS_SRC" || fail "T2 restore"
T2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_settings_page_emits > "$LOG_DIR/flip-settings-T2-restore.log" 2>&1 && echo 0 || echo $?)
echo "T2_RESTORE_RC=$T2_RESTORE_RC"
[ "$T2_RC" -ne 0 ] || fail "T2 must go red"
[ "$T2_RESTORE_RC" -eq 0 ] || fail "T2 restore must go green"

echo "T3 drop the composer caret"
python3 - "$CHAT_CSS" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = ".chat-composer-editor .tiptap {\n  cursor: text;\n"
new = ".chat-composer-editor .tiptap {\n"
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, new))
PY
T3_RC=$(run the_chat_and_drawer_css_carry_the_reference_motion_and_geometry T3 || echo $?)
echo "T3_RC=$T3_RC"
restore
cmp -s "$SNAP_DIR/chat.css" "$CHAT_CSS" || fail "T3 restore"
T3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_chat_and_drawer_css > "$LOG_DIR/flip-settings-T3-restore.log" 2>&1 && echo 0 || echo $?)
echo "T3_RESTORE_RC=$T3_RESTORE_RC"
[ "$T3_RC" -ne 0 ] || fail "T3 must go red"
[ "$T3_RESTORE_RC" -eq 0 ] || fail "T3 restore must go green"
rm -rf "$SNAP_DIR"
echo "FLIP_DONE all three legs went red and restored green"
