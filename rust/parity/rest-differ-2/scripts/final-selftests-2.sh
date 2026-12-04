#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=$WT/rust/tools/api-surface-diff.py
LOG=/tmp/rd/final-selftests-2.log
: > "$LOG"
cd "$WT" || exit 9
echo "HEAD=$(git rev-parse --short HEAD) DIRTY=$(git status --porcelain rust/tools/api-surface-diff.py | wc -l | tr -d ' ')" >> "$LOG"
echo "DIFF_VS_HEAD_LINES=$(git diff --numstat HEAD -- rust/tools/api-surface-diff.py | awk '{print "+"$1" -"$2}')" >> "$LOG"
echo "DISK_AVAIL_KIB=$(df -k / | awk 'NR==2 {print $4}') AT=$(date -u +%FT%TZ)" >> "$LOG"
for flag in --route-selftest --differ-fidelity-selftest --dispatch-clear-selftest --batch-route-selftest --enum-selftest --deprecation-selftest; do
  python3 rust/tools/api-surface-diff.py "$flag" > "/tmp/rd/fs2-${flag#--}.log" 2>&1
  echo "$flag RC=$? TAIL=$(tail -1 "/tmp/rd/fs2-${flag#--}.log" | cut -c1-90)" >> "$LOG"
done
python3 - <<'PY' >> "$LOG" 2>&1
import re
src = open("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py").read()
m = re.search(r"^def (collect_reference_routes)\(", src, re.M)
print("ANCHOR_LINES=%d" % (m.start() and src[:m.start()].count("\n") + 1))
PY
python3 rust/tools/api-surface-diff.py --determinism-check "$(ls -t rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json)" > /tmp/rd/fs2-determinism.log 2>&1
echo "DETERMINISM_RC=$? TAIL=$(tail -1 /tmp/rd/fs2-determinism.log | cut -c1-90)" >> "$LOG"
cat "$LOG"
