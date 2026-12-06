#!/bin/sh
# Flip-proof for the merge-gate tri-state. Each leg changes ONE branch and must redden exactly the pin
# that names it, then restore byte-identical.
#
#   A: Unknown folded into Denied  -> the old conflation, must bite an_unanswered_target_gates_as_unavailable_not_denied
#   B: message helper always denies -> must bite the same pin's wording assertion
set -u
cd "$(dirname "$0")/../../../../rust" || exit 3
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
F=crates/front-app/src/record_merge.rs
LOG=/tmp/fui-merge-flip.log
: > "$LOG"
cp "$F" /tmp/fui-merge-flip-snapshot.rs

run() {
  # One leg's own output goes to a scratch file so the FAILED count is never cumulative across legs.
  cargo test -j 1 -q -p nudge-front-app record_merge > /tmp/fui-merge-flip-leg.log 2>&1
  echo "$1_RC=$?" >> "$LOG"
  cat /tmp/fui-merge-flip-leg.log >> "$LOG"
  echo "$1_FAILED=$(grep -c 'FAILED' /tmp/fui-merge-flip-leg.log)" >> "$LOG"
  echo "$1_RESULT=$(grep -m1 'test result:' /tmp/fui-merge-flip-leg.log)" >> "$LOG"
}

run BASE
sed -i '' 's|        _ => MergePermissionDecision::Unknown,|        _ => MergePermissionDecision::Denied,|' "$F"
grep -q '_ => MergePermissionDecision::Denied,' "$F" && echo "FLIP_A_LANDED=yes" >> "$LOG" || echo "FLIP_A_LANDED=NO" >> "$LOG"
run FLIP_A
cp /tmp/fui-merge-flip-snapshot.rs "$F"
cmp -s "$F" /tmp/fui-merge-flip-snapshot.rs && echo "RESTORE_A_CLEAN=yes" >> "$LOG" || echo "RESTORE_A_CLEAN=NO" >> "$LOG"
run RESTORE_A

python3 - "$F" >> "$LOG" 2>&1 <<'PY'
import sys
p=sys.argv[1]
s=open(p,encoding='utf-8').read()
old='''        MergeGate::Unavailable => {
            format!("{MERGE_UNAVAILABLE_MESSAGE}. Merge stays disabled until the server answers.")
        }'''
new='''        MergeGate::Unavailable => format!("{MERGE_DENIED_MESSAGE} to merge."),'''
if old in s:
    open(p,'w',encoding='utf-8').write(s.replace(old,new))
    print("FLIP_B_LANDED=yes")
else:
    print("FLIP_B_LANDED=NO")
PY
run FLIP_B
cp /tmp/fui-merge-flip-snapshot.rs "$F"
cmp -s "$F" /tmp/fui-merge-flip-snapshot.rs && echo "RESTORE_B_CLEAN=yes" >> "$LOG" || echo "RESTORE_B_CLEAN=NO" >> "$LOG"
run RESTORE_B
# Both flips target the same pin, so the expected reading across the whole log is 2.
echo "PIN_RED_TOTAL=$(grep -c 'an_unanswered_target_gates_as_unavailable_not_denied .* FAILED' "$LOG")" >> "$LOG"
git diff --quiet "$F" && echo "TREE_CLEAN=yes" >> "$LOG" || echo "TREE_CLEAN=NO" >> "$LOG"
echo "FLIP_DONE" >> "$LOG"
