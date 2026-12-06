#!/bin/sh
# Flip proof for the CC-7 caret pin (the_caret_follows_the_text_colour_the_reference_computes). Each leg
# breaks exactly one of the two requirements the pin asserts: C1 removes the caret declaration, C2 puts the
# caret back on the primary font-colour token (the value the two-sided capture proved diverges from the
# element colour). -j 1 in the lane's own target dir so a concurrent canonical gate is untouched.
set -eu

REPO="$(cd "$(dirname "$0")/../../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui}"
CSS="$RUST_DIR/crates/front-app/assets/style.css"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui/caret}"
FILTER=caret_follows_the_text_colour
DECLARE='input, textarea { caret-color: currentColor; }'
TOKEN='input, textarea { caret-color: var(--t-font-color-primary); }'

SNAP_DIR="$(mktemp -d /tmp/frontui-caret.XXXXXX)"
cp "$CSS" "$SNAP_DIR/style.css"

restore() {
    cp "$SNAP_DIR/style.css" "$CSS"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

leg() {
    label="$1"
    CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 1 -p nudge-front-app --bins -- --test-threads=1 "$FILTER" \
        > "$LOG_DIR/flip-$label.log" 2>&1 && echo 0 || echo $?
}

cd "$RUST_DIR"
echo "TIP=$(git rev-parse --short HEAD)"
BASE_RC=$(leg base)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:|^test .* \.\.\. (ok|FAILED)" "$LOG_DIR/flip-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 drop the caret declaration"
python3 - "$CSS" "$DECLARE" <<'PY'
import sys
path, decl = sys.argv[1], sys.argv[2]
src = open(path).read()
assert src.count(decl) == 1, src.count(decl)
open(path, 'w').write(src.replace(decl, ""))
PY
grep -c "caret-color: currentColor" "$CSS" | sed 's/^/C1_decl_now=/' || true
C1_RC=$(leg C1)
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-C1.log" || true
restore
cmp -s "$SNAP_DIR/style.css" "$CSS" || fail "C1 restore"
C1_RESTORE_RC=$(leg C1-restore)
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

echo "C2 put the caret back on the primary font-colour token"
python3 - "$CSS" "$DECLARE" "$TOKEN" <<'PY'
import sys
path, decl, swap = sys.argv[1], sys.argv[2], sys.argv[3]
src = open(path).read()
assert src.count(decl) == 1, src.count(decl)
open(path, 'w').write(src.replace(decl, swap))
PY
grep -c "caret-color: var(--t-font-color-primary)" "$CSS" | sed 's/^/C2_token_now=/'
C2_RC=$(leg C2)
echo "C2_RC=$C2_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-C2.log" || true
restore
cmp -s "$SNAP_DIR/style.css" "$CSS" || fail "C2 restore"
C2_RESTORE_RC=$(leg C2-restore)
echo "C2_RESTORE_RC=$C2_RESTORE_RC"
[ "$C2_RC" -ne 0 ] || fail "C2 must go red"
[ "$C2_RESTORE_RC" -eq 0 ] || fail "C2 restore must go green"

rm -rf "$SNAP_DIR"
echo "WORKTREE_DIRTY=$(git status --porcelain | wc -l)"
echo "FLIP_DONE both caret requirements went red and restored green"
