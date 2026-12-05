#!/bin/sh
# Flip proof for the census-plane pins: the file-upload and record-permissions
# callers must ride the metadata plane (the reference serves those roots on
# /metadata only), and the command menu must carry no listbox or option roles.
set -eu

REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui}"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui}"

CORE_SRC="$RUST_DIR/crates/front-core/src/file_upload.rs"
APP_SRC="$RUST_DIR/crates/front-app/src/record_merge.rs"
MENU_SRC="$RUST_DIR/crates/front-app/src/command_menu.rs"
RECORD_SRC="$RUST_DIR/crates/front-app/src/record_index.rs"

SNAP_DIR="$(mktemp -d /tmp/frontui-census.XXXXXX)"
cp "$CORE_SRC" "$SNAP_DIR/file_upload.rs"
cp "$APP_SRC" "$SNAP_DIR/record_merge.rs"
cp "$MENU_SRC" "$SNAP_DIR/command_menu.rs"
cp "$RECORD_SRC" "$SNAP_DIR/record_index.rs"

restore() {
    cp "$SNAP_DIR/file_upload.rs" "$CORE_SRC"
    cp "$SNAP_DIR/record_merge.rs" "$APP_SRC"
    cp "$SNAP_DIR/command_menu.rs" "$MENU_SRC"
    cp "$SNAP_DIR/record_index.rs" "$RECORD_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

run_pins() {
    rc=0
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-core -- --test-threads=1 upload \
        > "$LOG_DIR/census-core.log" 2>&1 || rc=1
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 command_menu_carries_no_listbox \
        > "$LOG_DIR/census-menu.log" 2>&1 || rc=1
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 record_permissions_query_rides \
        > "$LOG_DIR/census-merge.log" 2>&1 || rc=1
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 name_cell_opens_the_full_record_page \
        > "$LOG_DIR/census-show.log" 2>&1 || rc=1
    return $rc
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=0
run_pins || BASE_RC=$?
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/census-core.log" "$LOG_DIR/census-menu.log" "$LOG_DIR/census-merge.log" "$LOG_DIR/census-show.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 put the callers back on the core plane"
python3 - "$CORE_SRC" "$APP_SRC" <<'PY'
import sys
core, app = sys.argv[1], sys.argv[2]
src = open(core).read()
assert src.count("RequestOptions::new(Endpoint::Metadata)") == 2
open(core, 'w').write(src.replace("RequestOptions::new(Endpoint::Metadata)", "RequestOptions::new(Endpoint::Core)"))
src = open(app).read()
old = "    RequestOptions::new(Endpoint::Metadata)\n        .variables(serde_json::json!({\"targets\": targets}))"
assert src.count(old) == 1
open(app, 'w').write(src.replace(old, "    RequestOptions::new(Endpoint::Core)\n        .variables(serde_json::json!({\"targets\": targets}))"))
PY
C1_RC=0
run_pins || C1_RC=$?
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/census-core.log" "$LOG_DIR/census-menu.log" "$LOG_DIR/census-merge.log" "$LOG_DIR/census-show.log" || true
restore
cmp -s "$SNAP_DIR/file_upload.rs" "$CORE_SRC" || fail "C1 restore (core)"
cmp -s "$SNAP_DIR/record_merge.rs" "$APP_SRC" || fail "C1 restore (merge)"
C1_RESTORE_RC=0
run_pins || C1_RESTORE_RC=$?
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

echo "C2 put the option role back on the command menu items"
python3 - "$MENU_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = "                                                    id=item.id.clone()\n"
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, old + '                                                    role="option"\n'))
PY
C2_RC=0
run_pins || C2_RC=$?
echo "C2_RC=$C2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/census-core.log" "$LOG_DIR/census-menu.log" "$LOG_DIR/census-merge.log" "$LOG_DIR/census-show.log" || true
restore
cmp -s "$SNAP_DIR/command_menu.rs" "$MENU_SRC" || fail "C2 restore"
C2_RESTORE_RC=0
run_pins || C2_RESTORE_RC=$?
echo "C2_RESTORE_RC=$C2_RESTORE_RC"
[ "$C2_RC" -ne 0 ] || fail "C2 must go red"
[ "$C2_RESTORE_RC" -eq 0 ] || fail "C2 restore must go green"

echo "C3 point the name cell at the wrong record route"
python3 - "$RECORD_SRC" <<'PY2'
import sys
path = sys.argv[1]
src = open(path).read()
old = '    format!("/object/{singular}/{record_id}")'
assert src.count(old) == 1, src.count(old)
open(path, 'w').write(src.replace(old, '    format!("/records/{singular}/{record_id}")'))
PY2
C3_RC=0
run_pins || C3_RC=$?
echo "C3_RC=$C3_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/census-core.log" "$LOG_DIR/census-menu.log" "$LOG_DIR/census-merge.log" "$LOG_DIR/census-show.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$RECORD_SRC" || fail "C3 restore"
C3_RESTORE_RC=0
run_pins || C3_RESTORE_RC=$?
echo "C3_RESTORE_RC=$C3_RESTORE_RC"
[ "$C3_RC" -ne 0 ] || fail "C3 must go red"
[ "$C3_RESTORE_RC" -eq 0 ] || fail "C3 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE every census leg went red and restored green"
