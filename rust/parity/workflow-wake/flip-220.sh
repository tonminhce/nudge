#!/bin/sh
# Non-vacuity proof for the WAIT/wake-up pins (#220/#222), same shape as
# parity/core-workflows/flip-203.sh. Each leg writes its own log and prints an rc marker,
# so the verdict comes from the marker in the output rather than from the wrapper's exit code.
#
#   FLIP1 removes the driver arm that turns a suspended step into a pendingWakeUp row.
#   FLIP2 removes the record-event producer that arms an EVENT wake-up.
#
# Env is read from /tmp/ww-test.env (never committed — it holds the DSN).
# Usage: sh parity/workflow-wake/flip-220.sh <1|2>

set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-wake
LEG=${1:-1}
FILTER=workflow::wake::db_tests

if [ ! -f /tmp/ww-test.env ]; then
  echo "FLIP_PREP_FAILED=no /tmp/ww-test.env"
  exit 1
fi

case "$LEG" in
  1) TARGET=crates/server/src/workflow/runner/execute.rs
     PATTERN='if output.wait.is_some() {' ;;
  2) TARGET=crates/server/src/workflow/dispatcher.rs
     PATTERN='if let Err(error) = schedule_event_wake_ups(&self.state, batch).await {' ;;
  *) echo "FLIP_PREP_FAILED=unknown leg $LEG"; exit 1 ;;
esac

cd "$WT/rust" || exit 1
cp "$TARGET" /tmp/ww-flip-backup.rs || exit 1
python3 - "$TARGET" "$PATTERN" <<'PY'
import sys
path, needle = sys.argv[1], sys.argv[2]
lines = open(path).read().split("\n")
hits = [i for i, l in enumerate(lines) if needle in l]
if len(hits) != 1:
    print("FLIP_PREP_FAILED=hits=%s" % len(hits))
    raise SystemExit(1)
i = hits[0]
if needle.startswith("if output.wait"):
    lines[i] = "                        if false {"
else:
    lines[i] = "        if let Err(error) = Ok::<(), String>(()) {"
open(path, "w").write("\n".join(lines))
print("FLIPPED_LINE=%d" % (i + 1))
PY
[ $? -ne 0 ] && { echo "FLIP_PREP_FAILED"; cp /tmp/ww-flip-backup.rs "$TARGET"; exit 1; }

. /tmp/ww-test.env
export NUDGE_TEST_DATABASE_URL TEST_REDIS_URL=redis://127.0.0.1:6379/9 \
       TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15 NUDGE_REQUIRE_REDIS_TESTS=1
cargo test -j 2 -p nudge-server --lib -- "$FILTER" > "/tmp/ww-flip${LEG}-red.log" 2>&1
echo "FLIP${LEG}_RED_RC=$?"
grep -E "^running|^test result|panicked at|assertion" "/tmp/ww-flip${LEG}-red.log" | head -12

cp /tmp/ww-flip-backup.rs "$TARGET"
echo "RESTORED_DIFF_LINES=$(git diff --numstat -- "$TARGET" | wc -l | tr -d ' ')"

cargo test -j 2 -p nudge-server --lib -- "$FILTER" > "/tmp/ww-flip${LEG}-green.log" 2>&1
echo "FLIP${LEG}_GREEN_RC=$?"
grep -E "^running|^test result" "/tmp/ww-flip${LEG}-green.log" | head -4
