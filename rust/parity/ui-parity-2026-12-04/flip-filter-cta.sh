#!/bin/sh
# Flip proof for the #202 filter CTA pins.
#
# Every leg corrupts the product code, runs the pinned test, and expects RED
# (rc 101). The script restores the byte-exact snapshot after every leg and
# proves the restore with cmp.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity-native}"
RUST_SRC="$REPO/rust/crates/front-app/src/record_index.rs"
CSS_SRC="$REPO/rust/crates/front-app/assets/record-filters.css"
SNAP_DIR="$(mktemp -d /tmp/ui-parity-flip.XXXXXX)"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"

BASE_RUST="$SNAP_DIR/record_index.rs"
BASE_CSS="$SNAP_DIR/record-filters.css"
cp "$RUST_SRC" "$BASE_RUST"
cp "$CSS_SRC" "$BASE_CSS"

run_pin() {
    name="$1"
    cd "$RUST_DIR"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 "$name" \
        > "$LOG_DIR/flip-$2.log" 2>&1
    echo "$?"
}

restore() {
    cp "$BASE_RUST" "$RUST_SRC"
    cp "$BASE_CSS" "$CSS_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "F1 remove the filter popover header row"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
start = src.index('        <div class="record-filter-header">')
end = src.index('</div>\n        <form\n            class="record-filter-form"', start) + len('</div>\n')
open(path, 'w').write(src[:start] + src[end:])
PY
F1_RC=$(run_pin the_filter_panel_renders_the_reference_header F1 || echo $?)
echo "F1_RC=$F1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-F1.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "F1 restore"
F1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-F1-restore.log" 2>&1 && echo 0 || echo $?)
echo "F1_RESTORE_RC=$F1_RESTORE_RC"
[ "$F1_RC" -ne 0 ] || fail "F1 must go red"
[ "$F1_RESTORE_RC" -eq 0 ] || fail "F1 restore must go green"

echo "F2 drop the autofocus from the filter search field"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
assert src.count('                    autofocus\n') == 1
open(path, 'w').write(src.replace('                    autofocus\n', ''))
PY
F2_RC=$(run_pin the_filter_panel_autofocuses_the_search_field F2 || echo $?)
echo "F2_RC=$F2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-F2.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "F2 restore"
F2_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-F2-restore.log" 2>&1 && echo 0 || echo $?)
echo "F2_RESTORE_RC=$F2_RESTORE_RC"
[ "$F2_RC" -ne 0 ] || fail "F2 must go red"
[ "$F2_RESTORE_RC" -eq 0 ] || fail "F2 restore must go green"

echo "F3 narrow the filter popover to 320px"
python3 - "$CSS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
assert src.count('  width: 322px;\n') == 1
open(path, 'w').write(src.replace('  width: 322px;\n', '  width: 320px;\n'))
PY
F3_RC=$(run_pin the_filter_cta_css_carries_the_reference_geometry F3 || echo $?)
echo "F3_RC=$F3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-F3.log" || true
restore
cmp -s "$BASE_CSS" "$CSS_SRC" || fail "F3 restore"
F3_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-F3-restore.log" 2>&1 && echo 0 || echo $?)
echo "F3_RESTORE_RC=$F3_RESTORE_RC"
[ "$F3_RC" -ne 0 ] || fail "F3 must go red"
[ "$F3_RESTORE_RC" -eq 0 ] || fail "F3 restore must go green"

echo "F4 fade the filter popover panel"
python3 - "$CSS_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
assert src.count('  transition: none;\n') == 1
open(path, 'w').write(src.replace('  transition: none;\n', '  transition: opacity 0.15s ease-out;\n'))
PY
F4_RC=$(run_pin the_filter_cta_css_does_not_fade_the_panel F4 || echo $?)
echo "F4_RC=$F4_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-F4.log" || true
restore
cmp -s "$BASE_CSS" "$CSS_SRC" || fail "F4 restore"
F4_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-F4-restore.log" 2>&1 && echo 0 || echo $?)
echo "F4_RESTORE_RC=$F4_RESTORE_RC"
[ "$F4_RC" -ne 0 ] || fail "F4 must go red"
[ "$F4_RESTORE_RC" -eq 0 ] || fail "F4 restore must go green"

echo "F5 drop the autofocus from the sort search field"
python3 - "$RUST_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = '                data-focus-ring="false"\n                autofocus\n'
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, '                data-focus-ring="false"\n'))
PY
F5_RC=$(run_pin the_sort_popup_autofocuses_its_search_field F5 || echo $?)
echo "F5_RC=$F5_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-F5.log" || true
restore
cmp -s "$BASE_RUST" "$RUST_SRC" || fail "F5 restore"
F5_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 the_filter_ \
    > "$LOG_DIR/flip-F5-restore.log" 2>&1 && echo 0 || echo $?)
echo "F5_RESTORE_RC=$F5_RESTORE_RC"
[ "$F5_RC" -ne 0 ] || fail "F5 must go red"
[ "$F5_RESTORE_RC" -eq 0 ] || fail "F5 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE all five legs went red and restored green"
