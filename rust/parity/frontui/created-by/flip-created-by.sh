#!/bin/sh
# Flip proof for the created-by cell pin: the actor name must be trimmed.
set -eu

REPO="$(cd "$(dirname "$0")/../../../.." && pwd)"
RUST_DIR="$REPO/rust"
TARGET_DIR="${FLIP_TARGET_DIR:-/tmp/nudge-target-front-ui}"
INDEX_SRC="$RUST_DIR/crates/front-app/src/record_index.rs"
LOG_DIR="${FLIP_LOG_DIR:-$REPO/rust/parity/frontui/created-by}"
JOBS="${FLIP_JOBS:-2}"

SNAP_DIR="$(mktemp -d /tmp/frontui-createdby.XXXXXX)"
cp "$INDEX_SRC" "$SNAP_DIR/record_index.rs"

restore() {
    cp "$SNAP_DIR/record_index.rs" "$INDEX_SRC"
}

fail() {
    echo "FLIP_FAILED $1"
    restore
    exit 1
}

cd "$RUST_DIR"
echo "BASE_LEG"
BASE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j "$JOBS" -p nudge-front-app -- --test-threads=1 created_by_cell \
    > "$LOG_DIR/flip-base.log" 2>&1 && echo 0 || echo $?)
echo "BASE_RC=$BASE_RC"
grep -E "^test result:" "$LOG_DIR/flip-base.log" || true
[ "$BASE_RC" -eq 0 ] || fail "base leg must be green"

echo "C1 trim the actor name"
python3 - "$INDEX_SRC" <<'PY'
import sys
path = sys.argv[1]
src = open(path).read()
old = "                let label = name.clone();\n"
assert src.count(old) == 1
open(path, 'w').write(src.replace(old, "                let label = name.trim().to_owned();\n"))
PY
C1_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j "$JOBS" -p nudge-front-app -- --test-threads=1 created_by_cell \
    > "$LOG_DIR/flip-C1.log" 2>&1 && echo 0 || echo $?)
echo "C1_RC=$C1_RC"
grep -E "^test .* FAILED|^test result:" "$LOG_DIR/flip-C1.log" || true
restore
cmp -s "$SNAP_DIR/record_index.rs" "$INDEX_SRC" || fail "C1 restore"
C1_RESTORE_RC=$(CARGO_TARGET_DIR="$TARGET_DIR" cargo test -j "$JOBS" -p nudge-front-app -- --test-threads=1 created_by_cell \
    > "$LOG_DIR/flip-C1-restore.log" 2>&1 && echo 0 || echo $?)
echo "C1_RESTORE_RC=$C1_RESTORE_RC"
[ "$C1_RC" -ne 0 ] || fail "C1 must go red"
[ "$C1_RESTORE_RC" -eq 0 ] || fail "C1 restore must go green"

rm -rf "$SNAP_DIR"
echo "FLIP_DONE the created-by leg went red and restored green"
