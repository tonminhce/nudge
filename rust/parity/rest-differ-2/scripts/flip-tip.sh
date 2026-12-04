#!/bin/sh
# Flip proof on the pushed tip: each route leg must go RED when its rule is removed,
# then restore byte-exact and read GREEN again. Python selftests exit 1 (not cargo's 101).
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=$WT/rust/tools/api-surface-diff.py
LOG=/tmp/rd/flip-tip.log
: > "$LOG"
cd "$WT" || exit 9
echo "HEAD=$(git rev-parse --short HEAD) DIRTY=$(git status --porcelain | wc -l | tr -d ' ')" >> "$LOG"
cp "$D" /tmp/rd/differ-at-tip.py
echo "TIP_BLOB=$(git rev-parse HEAD:rust/tools/api-surface-diff.py | cut -c1-12)" >> "$LOG"
echo "PRE_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"

run_flip() {
  name=$1
  flag=$2
  python3 "/tmp/rd/mut-$name.py" >> "$LOG" 2>&1
  echo "$name APPLY_RC=$?" >> "$LOG"
  python3 "$D" "$flag" > "/tmp/rd/flip-$name.log" 2>&1
  echo "=== $name flag=$flag FLIP_RC=$?" >> "$LOG"
  echo "$name NAMED_FAILS=$(grep -c '^FAIL' "/tmp/rd/flip-$name.log")" >> "$LOG"
  grep '^FAIL' "/tmp/rd/flip-$name.log" | head -4 | cut -c1-210 >> "$LOG"
  cp /tmp/rd/differ-at-tip.py "$D"
  echo "$name RESTORED_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"
}

run_flip f287 --dispatch-clear-selftest
run_flip f253 --route-selftest

echo "POST_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"
cmp -s /tmp/rd/differ-at-tip.py "$D" && echo "RESTORED_IDENTICAL=1" >> "$LOG" || echo "RESTORED_IDENTICAL=0" >> "$LOG"
echo "WORKTREE_CLEAN_AFTER=$(git status --porcelain | wc -l | tr -d ' ')" >> "$LOG"
for flag in --route-selftest --dispatch-clear-selftest --differ-fidelity-selftest \
            --batch-route-selftest --enum-selftest --deprecation-selftest; do
  python3 "$D" "$flag" > "/tmp/rd/green-tip${flag}.log" 2>&1
  echo "GREEN_TIP $flag RC=$?" >> "$LOG"
done
cat "$LOG"
