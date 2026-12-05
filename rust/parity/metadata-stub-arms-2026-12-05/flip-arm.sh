#!/usr/bin/env bash
# Proves an arming pin is not vacuous: remove the arm, the root must go back to
# answering the stub value, so the pin has to fail with zero compile errors.
set -uo pipefail
ROOT="${1:?root name}"
PIN="${2:?pin test name}"
WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
SRC="$WT/rust/crates/server/src/metadata/api/handlers.rs"
SNAP_DIR="/tmp/mc-arm-snap-${ROOT}"
LOG="$WT/rust/parity/metadata-stub-arms-2026-12-05/logs-arm-flip${LOG_SUFFIX:-}.log"
source "$WT/rust/tools/pg-shared.sh"
export CARGO_TARGET_DIR="$WT/rust/target"
mkdir -p "$SNAP_DIR"
cp "$SRC" "$SNAP_DIR/handlers.rs"
# `cp` then `diff` against the same snapshot only proves the copy happened. The blob hash is the
# check that the file returned to the exact pre-flip bytes, so a half-written restore cannot read as
# a green restore leg.
PRE_HASH=$(git -C "$WT/rust" hash-object "$SRC")
: > "$LOG"
cd "$WT/rust" || exit 2

echo "FLIP_START=$(date -u +%FT%TZ) ROOT=$ROOT PIN=$PIN" | tee -a "$LOG"
python3 - "$SRC" "$ROOT" <<'PY' | tee -a "$LOG"
import re
import sys
path, root = sys.argv[1], sys.argv[2]
src = open(path).read()
# Two snake conventions: the naive one splits every capital, so `initiateOTPProvisioning` would become
# `initiate_o_t_p_provisioning`. The acronym-aware variant keeps a run of capitals together, which is how
# the handler is actually named. Both are tried so an armed root cannot escape the flip on spelling.
snakes = {
    re.sub(r"(?<!^)(?=[A-Z])", "_", root).lower(),
    re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", root).lower(),
}
patterns = []
# Arming mirrors the plane the reference serves the root on, so a query carrier is armed with
# `if ctx.is_query` and a mutation carrier with `if !ctx.is_query`. Both guards and both body shapes
# are tried, otherwise a query root escapes the flip on the guard word alone.
for guard in ('if !ctx.is_query', 'if ctx.is_query'):
    patterns += [
        '        "%s" %s => {\n            %s_root(ctx).await\n        }\n' % (root, guard, snake)
        for snake in sorted(snakes)
    ] + [
        '        "%s" %s => %s_root(ctx).await,\n' % (root, guard, snake)
        for snake in sorted(snakes)
    ]
for p in patterns:
    if p in src:
        open(path, "w").write(src.replace(p, "", 1))
        print("APPLIED=arm_removed chars=%d" % len(p))
        break
else:
    print("APPLIED=no_match patterns=%d" % len(patterns))
    sys.exit(3)
PY
if grep -q "APPLIED=no_match" "$LOG"; then
    echo "FLIP_ABORT=arm_text_not_matched" | tee -a "$LOG"
    exit 3
fi

DB=nudge_ui_parity
nudge_pg_up >> "$LOG" 2>&1
echo "DB_UP_RC=$? DB=$DB DB_STATE=$(nudge_pg_state)" >> "$LOG"
nudge_pg_recreate "$DB" >> "$LOG" 2>&1 || echo "DB_RECREATE_RC=$?" >> "$LOG"
export TEST_REDIS_URL="$(nudge_redis_url_live)"
export TEST_METADATA_REDIS_URL="$TEST_REDIS_URL"
export NUDGE_REQUIRE_REDIS_TESTS=1
export NUDGE_TEST_DATABASE_URL="$(nudge_pg_url "$DB")"

cargo test -j 2 -p nudge-server "$PIN" -- --nocapture > "$LOG.flip" 2>&1
echo "FLIP_RC=$?" >> "$LOG"
CE=$(grep '^error' "$LOG.flip" | grep -vc '^error: test failed')
echo "COMPILE_ERRORS=$CE" >> "$LOG"
echo "LEG_HIT_LINES=$(grep -c "\.\.\. FAILED" "$LOG.flip")" >> "$LOG"
grep -E "^test result:" "$LOG.flip" | sed 's/^/FLIP_RESULT=/' >> "$LOG"
sed -n '/panicked/,/note: run/p' "$LOG.flip" | head -8 | sed 's/^/PANIC=/' >> "$LOG"

cp "$SNAP_DIR/handlers.rs" "$SRC"
POST_HASH=$(git -C "$WT/rust" hash-object "$SRC")
if [ "$PRE_HASH" = "$POST_HASH" ]; then
    echo "RESTORE_MATCH=1 blob=$POST_HASH" >> "$LOG"
else
    echo "RESTORE_MATCH=0 pre=$PRE_HASH post=$POST_HASH ABORT=restore_leg_would_not_be_a_verdict" >> "$LOG"
    exit 4
fi
cargo test -j 2 -p nudge-server "$PIN" -- --nocapture > "$LOG.restore" 2>&1
echo "RESTORE_RC=$?" >> "$LOG"
grep -E "^test result:" "$LOG.restore" | sed 's/^/RESTORE_RESULT=/' >> "$LOG"
echo "FLIP_DONE=$(date -u +%FT%TZ)" >> "$LOG"
grep -E "^(FLIP_|COMPILE_ERRORS|LEG_HIT|RESTORE_|DB_|APPLIED|FLIP_ABORT)" "$LOG"
