#!/bin/sh
# Flip proof for #201-q/r/s: the drawer's three button glyphs and the wrapper that hides them.
# Each leg mutates one product literal, runs only the pin, and requires a real FAILED result line
# (not a compile error) before restoring to green.
set -eu
LOCK=/tmp/ui-parity-201.lock
if [ -f "$LOCK" ] && kill -0 "$(cat "$LOCK")" 2>/dev/null; then
    echo "ANOTHER_RUNNER pid=$(cat "$LOCK")"
    exit 4
fi
echo "$$" > "$LOCK"
REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity}"
LAYOUT_SRC="$RUST_DIR/crates/front-app/src/layout.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"
PIN=the_drawer_button_icons_use_the_reference_glyphs_behind_a_hidden_wrapper
SUMMARY="$LOG_DIR/flip-201-summary.txt"
SNAP_DIR="$(mktemp -d /tmp/ui-parity-201.XXXXXX)"
cp "$LAYOUT_SRC" "$SNAP_DIR/layout.rs"
restore() { cp "$SNAP_DIR/layout.rs" "$LAYOUT_SRC"; }
cleanup() {
    if [ -f "$SNAP_DIR/layout.rs" ]; then restore; rm -rf "$SNAP_DIR"; fi
    rm -f "$LOCK"
    :
}
trap cleanup EXIT INT TERM
fail() { echo "FLIP_FAILED $1" | tee -a "$SUMMARY"; exit 1; }
stamp() { echo "$1" | tee -a "$SUMMARY"; }
leg() {
    cd "$RUST_DIR"
    rc=0
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$1" \
        > "$LOG_DIR/flip-201-$2.log" 2>&1 || rc=$?
    echo "$rc"
}
check_red() {
    log="$LOG_DIR/flip-201-$1.log"
    if grep -Eq '^error\[E|^error: could not compile' "$log"; then
        fail "$1 compiled with errors, so its red is not a verdict"
    fi
    grep -q 'test result: FAILED' "$log" || fail "$1 went red without a FAILED result line"
    grep -q "$2" "$log" || fail "$1 the pin never ran"
}
check_ok_leg() {
    log="$LOG_DIR/flip-201-$1.log"
    if grep -Eq '^error\[E|^error: could not compile' "$log"; then fail "$1 compiled with errors"; fi
    grep -q 'test result: ok' "$log" || fail "$1 did not end with a passing result line"
    grep -q '1 passed' "$log" || fail "$1 did not run its pin"
}
mutate() {
    python3 - "$1" "$2" "$3" "$4" <<'PY'
import sys
path, old, new, want = sys.argv[1:5]
src = open(path).read()
found = src.count(old)
if found != int(want):
    sys.stderr.write(f"ANCHOR_MISS path={path} count={found} want={want}\n")
    sys.exit(3)
open(path, 'w').write(src.replace(old, new))
PY
}
flip_leg() {
    name="$1" file="$2" pin="$3" old="$4" new="$5"
    echo "$name"
    mutate "$file" "$old" "$new" 1 || fail "$name anchor did not resolve"
    rc=$(leg "$pin" "$name")
    stamp "${name}_RC=$rc"
    [ "$rc" -ne 0 ] || fail "$name stayed green, so its pin is vacuous"
    check_red "$name" "$pin"
    restore
    cmp -s "$SNAP_DIR/$(basename "$file")" "$file" || fail "$name restore is not byte-identical"
    rrc=$(leg "$pin" "$name-restore")
    stamp "${name}_RESTORE_RC=$rrc"
    [ "$rrc" -eq 0 ] || fail "$name restore stayed red"
    check_ok_leg "$name-restore"
}

EDIT_GLYPH='const DRAWER_EDIT_GLYPH: &str = "tool";'
EDIT_PENCIL='const DRAWER_EDIT_GLYPH: &str = "pencil";'
COLLAPSE_GLYPH='const DRAWER_COLLAPSE_GLYPH: &str = "layout-sidebar-left-collapse";'
COLLAPSE_OLD='const DRAWER_COLLAPSE_GLYPH: &str = "chevrons-left";'
EXPAND_GLYPH='const DRAWER_EXPAND_GLYPH: &str = "layout-sidebar-right-collapse";'
EXPAND_WRONG='const DRAWER_EXPAND_GLYPH: &str = "layout-sidebar-left-expand";'
TOGGLE_BODY='    if collapsed {
        DRAWER_EXPAND_GLYPH
    } else {
        DRAWER_COLLAPSE_GLYPH
    }
'
TOGGLE_SWAPPED='    if collapsed {
        DRAWER_COLLAPSE_GLYPH
    } else {
        DRAWER_EXPAND_GLYPH
    }
'
WRAPPER='        <span class="drawer-button-icon" aria-hidden="true">
'
WRAPPER_EXPOSED='        <span class="drawer-button-icon">
'
SIZE='const DRAWER_ICON_SIZE: u16 = 14;
'
SIZE_16='const DRAWER_ICON_SIZE: u16 = 16;
'

: > "$SUMMARY"
stamp "FLIP_START $(date -u +%Y-%m-%dT%H:%M:%SZ)"
BASE_RC=$(leg "$PIN" base)
stamp "BASE_RC=$BASE_RC"
[ "$BASE_RC" -eq 0 ] || fail "the drawer icon pin is red before any flip"
check_ok_leg base

flip_leg F1 "$LAYOUT_SRC" "$PIN" "$EDIT_GLYPH" "$EDIT_PENCIL"
flip_leg F2 "$LAYOUT_SRC" "$PIN" "$COLLAPSE_GLYPH" "$COLLAPSE_OLD"
flip_leg F3 "$LAYOUT_SRC" "$PIN" "$EXPAND_GLYPH" "$EXPAND_WRONG"
flip_leg F4 "$LAYOUT_SRC" "$PIN" "$TOGGLE_BODY" "$TOGGLE_SWAPPED"
flip_leg F5 "$LAYOUT_SRC" "$PIN" "$WRAPPER" "$WRAPPER_EXPOSED"
flip_leg F6 "$LAYOUT_SRC" "$PIN" "$SIZE" "$SIZE_16"

git -C "$REPO" diff --stat -- rust/crates/front-app/src/layout.rs | tee -a "$SUMMARY"
stamp "FLIP_DONE $(date -u +%Y-%m-%dT%H:%M:%SZ) six legs went red with a FAILED line and restored green"
