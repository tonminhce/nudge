#!/bin/sh
# Flip proof for the caret colour pin: the shared stylesheet must declare the caret colour.
set -eu

REPO="$(cd "$(dirname "$0")/../../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui}"
CSS="$RUST_DIR/crates/front-app/assets/style.css"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui/caret}"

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

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 caret_draws_in_the_reference \
    > "$LOG_DIR/flip-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 drop the caret declaration"
python3 - "$CSS" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = "input, textarea { caret-color: var(--t-font-color-primary); }\n"
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, ""))
PY
C1_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 caret_draws_in_the_reference \
    > "$LOG_DIR/flip-C1.log" 2>&1 && echo 0 || echo $?)
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-C1.log" || true
restore
cmp -s "$SNAP_DIR/style.css" "$CSS" || fail "C1 restore"
C1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j 2 -p nudge-front-app -- --test-threads=1 caret_draws_in_the_reference \
    > "$LOG_DIR/flip-C1-restore.log" 2>&1 && echo 0 || echo $?)
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE the caret leg went red and restored green"
