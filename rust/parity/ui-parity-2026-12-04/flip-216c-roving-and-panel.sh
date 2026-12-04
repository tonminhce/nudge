#!/bin/sh
# Flip proof for #216(c) the add-column roving focus and #216(d) the routed panel's focus contract.
# Each leg mutates one product literal, runs only its pin, and requires a real FAILED result line
# (not a compile error) before restoring to green.
set -eu
LOCK=/tmp/ui-parity-216c.lock
if [ -f "$LOCK" ] && kill -0 "$(cat "$LOCK")" 2>/dev/null; then
    echo "ANOTHER_RUNNER pid=$(cat "$LOCK")"
    exit 4
fi
echo "$$" > "$LOCK"
REPO="$(cd "$(dirname "$0")/../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-ui-parity}"
INDEX_SRC="$RUST_DIR/crates/front-app/src/record_index.rs"
PANEL_SRC="$RUST_DIR/crates/front-app/src/side_panel.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/ui-parity-2026-12-04}"
PIN_ROVING=the_add_column_popup_moves_the_focus_into_its_option_list
PIN_PANEL=the_routed_panel_leaves_the_focus_to_the_browser
SUMMARY="$LOG_DIR/flip-216c-summary.txt"
SNAP_DIR="$(mktemp -d /tmp/ui-parity-216b.XXXXXX)"
cp "$INDEX_SRC" "$SNAP_DIR/record_index.rs"
cp "$PANEL_SRC" "$SNAP_DIR/side_panel.rs"
restore() { cp "$SNAP_DIR/record_index.rs" "$INDEX_SRC"; cp "$SNAP_DIR/side_panel.rs" "$PANEL_SRC"; }
cleanup() {
    if [ -f "$SNAP_DIR/record_index.rs" ]; then restore; rm -rf "$SNAP_DIR"; fi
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
        > "$LOG_DIR/flip-216c-$2.log" 2>&1 || rc=$?
    echo "$rc"
}
# A red leg only counts when the crate compiled: cargo's own "error: test failed" trailer is not a
# compile failure, so only error[E..] / could not compile invalidates the verdict.
check_red() {
    log="$LOG_DIR/flip-216c-$1.log"
    if grep -Eq '^error\[E|^error: could not compile' "$log"; then
        fail "$1 compiled with errors, so its red is not a verdict"
    fi
    grep -q 'test result: FAILED' "$log" || fail "$1 went red without a FAILED result line"
    grep -q "$2" "$log" || fail "$1 the pin never ran"
}
check_ok_leg() {
    log="$LOG_DIR/flip-216c-$1.log"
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

OPT_TABINDEX='            tabindex=move || if roved.get() == index { "0" } else { "-1" }
'
FLAT_TABINDEX='            tabindex="-1"
'
FOOTER_TABINDEX='                tabindex=move || if state.focused.get() == add_column_footer_index(state) { "0" } else { "-1" }
'
DOWN='        "ArrowDown" => Some(AddColumnStep::Item((index + 1) % total)),
'
DOWN_CLAMP='        "ArrowDown" => Some(AddColumnStep::Item((index + 1).min(total - 1))),
'
UP='        "ArrowUp" => Some(AddColumnStep::Item((index + total - 1) % total)),
'
UP_STEP='        "ArrowUp" => Some(AddColumnStep::Item((index + total - 2) % total)),
'
FIELD_STEP='        "ArrowUp" if index == 0 => Some(AddColumnStep::SearchField),
'
ENTRY_UP='        "ArrowUp" => Some(AddColumnStep::Item(total - 1)),
'
ENTRY_UP_FIRST='        "ArrowUp" => Some(AddColumnStep::Item(0)),
'
CLOSE_BRANCH='            if !is_open && was_open.get_untracked() {
                release_panel_background();
            }
'
CLOSE_EMPTY='            if !is_open && was_open.get_untracked() {}
'
CLOSE_RETURN='            if !is_open && was_open.get_untracked() {
                release_panel_background();
                if let Some(button) = close_ref.get() {
                    let _ = button.focus();
                }
            }
'
PANEL_TAIL='            was_open.set(is_open);
        }
    });
'
PANEL_STEAL='            was_open.set(is_open);
            if is_open {
                if let Some(button) = close_ref.get() {
                    let _ = button.focus();
                }
            }
        }
    });
'

: > "$SUMMARY"
stamp "FLIP_START $(date -u +%Y-%m-%dT%H:%M:%SZ)"
BASE_RC=$(leg "$PIN_ROVING" base-rov)
stamp "BASE_ROVING_RC=$BASE_RC"
[ "$BASE_RC" -eq 0 ] || fail "the roving pin is red before any flip"
check_ok_leg base-rov
BASE2_RC=$(leg "$PIN_PANEL" base-panel)
stamp "BASE_PANEL_RC=$BASE2_RC"
[ "$BASE2_RC" -eq 0 ] || fail "the panel pin is red before any flip"
check_ok_leg base-panel

flip_leg V1 "$INDEX_SRC" "$PIN_ROVING" "$OPT_TABINDEX" ""
flip_leg V2 "$INDEX_SRC" "$PIN_ROVING" "$OPT_TABINDEX" "$FLAT_TABINDEX"
flip_leg V3 "$INDEX_SRC" "$PIN_ROVING" "$FOOTER_TABINDEX" ""
flip_leg V4 "$INDEX_SRC" "$PIN_ROVING" "$DOWN" "$DOWN_CLAMP"
flip_leg V5 "$INDEX_SRC" "$PIN_ROVING" "$UP" "$UP_STEP"
flip_leg V6 "$INDEX_SRC" "$PIN_ROVING" "$ENTRY_UP" "$ENTRY_UP_FIRST"
flip_leg V7 "$INDEX_SRC" "$PIN_ROVING" "$FIELD_STEP" ""
flip_leg W1 "$PANEL_SRC" "$PIN_PANEL" "$PANEL_TAIL" "$PANEL_STEAL"
flip_leg W2 "$PANEL_SRC" "$PIN_PANEL" "$CLOSE_BRANCH" "$CLOSE_RETURN"
flip_leg W3 "$PANEL_SRC" "$PIN_PANEL" "$CLOSE_BRANCH" "$CLOSE_EMPTY"

git -C "$REPO" diff --stat -- rust/crates/front-app/src/record_index.rs rust/crates/front-app/src/side_panel.rs \
    | tee -a "$SUMMARY"
stamp "FLIP_DONE $(date -u +%Y-%m-%dT%H:%M:%SZ) ten legs went red with a FAILED line and restored green"
