#!/usr/bin/env bash
set -u

cd "$(dirname "$0")/../.." || exit 2
LIVE=crates/server/src/workflow/actions/live.rs
LOG=${FLIP_LOG:-/tmp/mcp-tool-159-flip.log}
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-target-mcp-tool}
export NUDGE_TEST_DATABASE_URL=${NUDGE_TEST_DATABASE_URL:-postgres://postgres:postgres@127.0.0.1:5444/nudge_mcp_159_flip}
export TEST_REDIS_URL=redis://127.0.0.1:6379/0
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15

pin=${1:-}

if [ -z "$pin" ]; then
  echo "flip.sh needs the name of the test that must go red"
  exit 2
fi

cp "$LIVE" "$LIVE.flipbak"
trap 'cp "$LIVE.flipbak" "$LIVE"; rm -f "$LIVE.flipbak"' EXIT

python3 - "$LIVE" <<'PY'
import sys

path = sys.argv[1]
lines = open(path).read().split("\n")
start = None

for index, line in enumerate(lines):
    if line.strip() == "if kind == WorkflowActionType::McpTool {":
        start = index
        break

if start is None:
    print("FLIP_NOT_APPLIED=MCP_TOOL")
    sys.exit(3)

end = start
while lines[end].strip() != "}":
    end += 1
end += 1

del lines[start:end]
open(path, "w").write("\n".join(lines))
print("FLIP_CUT=MCP_TOOL")
PY
cut_rc=$?

if [ "$cut_rc" -ne 0 ]; then
  echo "FLIP_CUT_RC=$cut_rc" | tee -a "$LOG"
  exit 1
fi

leg() {
  local out=$1
  local matched

  cargo test -j 2 -p nudge-server --lib workflow::actions::live::live_step_db_tests > "$out" 2>&1
  local rc=$?
  matched=$(grep -cE "^test workflow::actions::.* \.\.\. (ok|FAILED)$" "$out")
  echo "rc=$rc matched=$matched pin_line=$(grep -E "^test .*$pin \.\.\. (ok|FAILED)$" "$out" | head -1)" >> "$LOG"

  return $rc
}

echo "FLIP_START pin=$pin" >> "$LOG"

leg /tmp/flip-red-mcp-tool.log
red_rc=$?
echo "FLIP_RED_RC=$red_rc" | tee -a "$LOG"
grep -E "test result:|^test .*$pin \.\.\. (ok|FAILED)$" /tmp/flip-red-mcp-tool.log | tee -a "$LOG"

cp "$LIVE.flipbak" "$LIVE"

leg /tmp/flip-green-mcp-tool.log
green_rc=$?
echo "FLIP_GREEN_RC=$green_rc" | tee -a "$LOG"
grep -E "test result:|^test .*$pin \.\.\. (ok|FAILED)$" /tmp/flip-green-mcp-tool.log | tee -a "$LOG"

if [ "$red_rc" -eq 101 ] && grep -qE "^test .*$pin \.\.\. FAILED$" /tmp/flip-red-mcp-tool.log; then
  red_ok=1
else
  red_ok=0
fi

if [ "$green_rc" -ne 0 ] || ! grep -qE "^test .*$pin \.\.\. ok$" /tmp/flip-green-mcp-tool.log; then
  green_ok=0
else
  green_ok=1
fi

if [ "$red_ok" -eq 1 ] && [ "$green_ok" -eq 1 ]; then
  echo "FLIP_VERDICT=MCP_TOOL NON_VACUOUS" | tee -a "$LOG"
  exit 0
fi

echo "FLIP_VERDICT=MCP_TOOL SUSPECT red_ok=$red_ok green_ok=$green_ok" | tee -a "$LOG"
exit 1
