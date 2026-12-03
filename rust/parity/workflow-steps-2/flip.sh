#!/usr/bin/env bash
set -u

cd "$(dirname "$0")/../.." || exit 2
LIVE=crates/server/src/workflow/actions/live.rs
LOG=${FLIP_LOG:-/tmp/wf-steps-2-flip.log}
export CARGO_TARGET_DIR=/tmp/nudge-target-wf-steps-2
export NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_wf_steps2
export TEST_REDIS_URL=${TEST_REDIS_URL:-redis://127.0.0.1:6379/0}
export TEST_METADATA_REDIS_URL=${TEST_METADATA_REDIS_URL:-redis://127.0.0.1:6380/15}

variant=${1:-}
pin=${2:-}

case "$variant" in
  CREATE_CALENDAR_EVENT) arm=CreateCalendarEvent ;;
  CLASSIFY) arm=Classify ;;
  AI_AGENT) arm=AiAgent ;;
  CODE) arm=Code ;;
  LOGIC_FUNCTION) arm=LogicFunction ;;
  *) echo "usage: flip.sh <CREATE_CALENDAR_EVENT|CLASSIFY|AI_AGENT|CODE|LOGIC_FUNCTION> <test-name>" ; exit 2 ;;
esac

if [ -z "$pin" ]; then
  echo "flip.sh needs the name of the test that must go red"
  exit 2
fi

cp "$LIVE" "$LIVE.flipbak"
LIVE_MD5_BEFORE=$(md5 -q "$LIVE")

report_restored() {
  restored=$(git diff --numstat HEAD -- "$LIVE" | awk '{s+=$1+$2} END{print s+0}')
  if [ "$(md5 -q "$LIVE")" = "$LIVE_MD5_BEFORE" ]; then identical=yes; else identical=no; fi
  echo "RESTORED_DIFF_LINES[$variant]=$restored identical_to_pre_flip=$identical" | tee -a "$LOG"
}

restore_live() {
  if [ -f "$LIVE.flipbak" ]; then
    if cp "$LIVE.flipbak" "$LIVE"; then
      rm -f "$LIVE.flipbak"
    else
      echo "RESTORE_FAILED=$variant flipbak_kept=yes" | tee -a "$LOG"
    fi
    report_restored
  fi
}

trap 'restore_live' EXIT
trap 'restore_live; exit 143' INT TERM HUP

python3 - "$LIVE" "$arm" <<'PY'
import sys

path, arm = sys.argv[1], sys.argv[2]
lines = open(path).read().split("\n")
start = None

for index, line in enumerate(lines):
    if line.strip().startswith(f"WorkflowActionType::{arm} =>"):
        start = index
        break

if start is None:
    print(f"FLIP_NOT_APPLIED={arm}")
    sys.exit(3)

end = start + 1

if lines[start].rstrip().endswith("{"):
    while lines[end].strip() != "}":
        end += 1
    end += 1

del lines[start:end]
open(path, "w").write("\n".join(lines))
print(f"FLIP_CUT={arm}")
PY
cut_rc=$?

if [ "$cut_rc" -ne 0 ]; then
  echo "FLIP_CUT_RC=$cut_rc" | tee -a "$LOG"
  exit 1
fi

leg() {
  local out=$1
  local matched

  cargo test -j 2 -p nudge-server --lib workflow::actions > "$out" 2>&1
  local rc=$?
  matched=$(grep -cE "^test workflow::actions::.* \.\.\. (ok|FAILED)$" "$out")
  echo "rc=$rc matched=$matched pin_line=$(grep -E "^test .*$pin \.\.\. (ok|FAILED)$" "$out" | head -1)" >> "$LOG"

  return $rc
}

echo "FLIP_START[$variant] pin=$pin" >> "$LOG"

leg /tmp/flip-red-$variant.log
red_rc=$?
echo "FLIP_RED_RC[$variant]=$red_rc" | tee -a "$LOG"
echo "FLIP_RED_RC=$red_rc" | tee -a "$LOG"
grep -E "test result:|^test .*$pin \.\.\. (ok|FAILED)$" /tmp/flip-red-$variant.log | tee -a "$LOG"

if ! cp "$LIVE.flipbak" "$LIVE"; then
  echo "RESTORE_FAILED=$variant stage=before_green green_pass_skipped=yes" | tee -a "$LOG"
  exit 1
fi

leg /tmp/flip-green-$variant.log
green_rc=$?
echo "FLIP_GREEN_RC[$variant]=$green_rc" | tee -a "$LOG"
echo "FLIP_GREEN_RC=$green_rc" | tee -a "$LOG"
grep -E "test result:|^test .*$pin \.\.\. (ok|FAILED)$" /tmp/flip-green-$variant.log | tee -a "$LOG"

if [ "$red_rc" -eq 101 ] && grep -qE "^test .*$pin \.\.\. FAILED$" /tmp/flip-red-$variant.log; then
  red_ok=1
else
  red_ok=0
fi

if [ "$green_rc" -ne 0 ] || ! grep -qE "^test .*$pin \.\.\. ok$" /tmp/flip-green-$variant.log; then
  green_ok=0
else
  green_ok=1
fi

if [ "$red_ok" -eq 1 ] && [ "$green_ok" -eq 1 ]; then
  echo "FLIP_VERDICT[$variant]=NON_VACUOUS" | tee -a "$LOG"
  echo "FLIP_VERDICT=$variant NON_VACUOUS" | tee -a "$LOG"
  exit 0
fi

echo "FLIP_VERDICT[$variant]=SUSPECT red_ok=$red_ok green_ok=$green_ok" | tee -a "$LOG"
echo "FLIP_VERDICT=$variant SUSPECT red_ok=$red_ok green_ok=$green_ok" | tee -a "$LOG"
exit 1
