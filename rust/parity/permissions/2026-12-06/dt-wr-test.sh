#!/usr/bin/env bash
# Prove the write_region ledger-argument fix by exercising the real function on three ledgers.
# Never touches the tracked rows file: branches B and C run on copies under /tmp.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
LOG=/tmp/dt-wr-test.log
: > "$LOG"
say() { printf '%s %s\n' "$(date -u +%H:%M:%S)" "$*" >> "$LOG"; }
ROW_LEDGER_PATH=$WT/rust/parity/coverage-census-2026-12-05/ledger-rows.md
SRC=$WT/rust/parity/permissions/ledger-rows.md

func=$(awk '/^write_region\(\)/,/^\}/' "$WT/rust/tools/measure-batch-ledger.sh")
echo "FUNC_LINES=$(printf '%s\n' "$func" | wc -l | tr -d ' ')"
eval "$func"

awk '/^<!-- BEGIN census-pr-rows -->$/{f=1;next} /^<!-- END census-pr-rows -->$/{f=0} f' "$SRC" \
  | grep '^| PR-' > /tmp/dt-wr-rows.txt
echo "ROWS_FILE=$(wc -l < /tmp/dt-wr-rows.txt | tr -d ' ')"

write_region PR pr /tmp/dt-wr-rows.txt
echo "A_CENSUS_LEDGER: $(grep 'PR_BLOCK' "$LOG" | tail -1)"

cp "$SRC" /tmp/dt-ledger-unchanged.md
write_region PR pr /tmp/dt-wr-rows.txt /tmp/dt-ledger-unchanged.md
echo "B_LANE_COPY: $(grep 'PR_BLOCK' "$LOG" | tail -1)"

cp "$SRC" /tmp/dt-ledger-stale.md
python3 - <<'PY'
import re
p = "/tmp/dt-ledger-stale.md"
t = open(p, encoding="utf8").read()
lines = t.splitlines(keepends=True)
out, dropped = [], 0
for l in lines:
    if dropped == 0 and re.match(r"^\| PR-9\d \|", l):
        dropped = 1
        continue
    out.append(l)
open(p, "w", encoding="utf8").write("".join(out))
print("STALE_COPY_DROPPED=%d" % dropped)
PY
echo "STALE_ROWS_BEFORE=$(awk '/^<!-- BEGIN census-pr-rows -->$/{f=1;next} /^<!-- END census-pr-rows -->$/{f=0} f' /tmp/dt-ledger-stale.md | grep -c '^| PR-')"
write_region PR pr /tmp/dt-wr-rows.txt /tmp/dt-ledger-stale.md
echo "C_STALE_COPY: $(grep 'PR_BLOCK' "$LOG" | tail -1)"
echo "STALE_ROWS_AFTER=$(awk '/^<!-- BEGIN census-pr-rows -->$/{f=1;next} /^<!-- END census-pr-rows -->$/{f=0} f' /tmp/dt-ledger-stale.md | grep -c '^| PR-')"
echo "STALE_MARKERS_AFTER=$(grep -cE '^<!-- (BEGIN|END) census-pr-rows -->$' /tmp/dt-ledger-stale.md)"
echo "TRACKED_UNTOUCHED=$(cd "$WT" && git status --porcelain rust/parity/permissions/ledger-rows.md | wc -l | tr -d ' ')"
