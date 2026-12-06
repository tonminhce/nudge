#!/bin/sh
# Proves, on this tip, that the two CSS pins the lane cites for CC-7 and CC-12 actually bite. The earlier
# leg reported rc=101 with no `test result:` line because it asked for `--lib`, which nudge-front-app does
# not have (its tests are in src/main.rs) — that is an invocation error, not a code verdict, so this reruns
# the gate's own shape (`--bins`) and then flips each asset rule the pin reads, one at a time, restoring and
# byte-comparing between flips. -j 1 in the lane's own target dir: a concurrent canonical gate is untouched.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
cd "$REPO/rust"
LOG=/tmp/fui-flip2
: > "$LOG.txt"
CSS=crates/front-app/assets/style.css

leg() {
  sh -c "cargo test -j 1 -p nudge-front-app --bins $1" > "$LOG-$2.log" 2>&1
  RC=$?
  RES=$(grep -c "^test result:" "$LOG-$2.log")
  RUN=$(grep -c "^running " "$LOG-$2.log")
  OK=$(grep "^test result:" "$LOG-$2.log" | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
  NAME=$(grep -oE "^test [a-z_:]*${3:-ZZZ}[a-z_]* \.\.\. (ok|FAILED)" "$LOG-$2.log" | head -1)
  echo "$2 rc=$RC running=$RUN results=$RES passed=$OK named=$NAME" | tee -a "$LOG.txt"
}

echo "TIP=$(git rev-parse --short HEAD) CSS_MTIME=$(stat -f %Sm -t '%F %T' $CSS)" | tee -a "$LOG.txt"
cp "$CSS" "$CSS.orig"

# baseline
leg "" baseline

# flip 1: the caret rule — back onto the primary token, the value the two-sided capture diverged on
python3 - "$CSS" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = "input, textarea { caret-color: currentColor; }"
assert s.count(old) == 1, s.count(old)
open(p, 'w', encoding='utf-8').write(
    s.replace(old, "input, textarea { caret-color: var(--t-font-color-primary); }")
)
print("FLIP1_LANDED")
PY
grep -c "caret-color" "$CSS" | sed 's/^/caret_color_now=/' | tee -a "$LOG.txt"
leg "the_caret_follows_the_text_colour_the_reference_computes" flip1 "the_caret_follows"
cp "$CSS.orig" "$CSS"
cmp -s "$CSS" "$CSS.orig" && echo "RESTORE1_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE1_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"

# flip 2: the toast stacking tier
python3 - "$CSS" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = ".t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: 10002;"
new = ".t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: var(--t-last-layer-z-index);"
assert s.count(old) == 1, s.count(old)
open(p, 'w', encoding='utf-8').write(s.replace(old, new))
print("FLIP2_LANDED")
PY
grep -c "z-index: 10002" "$CSS" | sed 's/^/toast_10002_now=/' | tee -a "$LOG.txt"
leg "the_toast_layer_carries_the_reference_stack_and_icon_layout" flip2 "the_toast_layer"
cp "$CSS.orig" "$CSS"
cmp -s "$CSS" "$CSS.orig" && echo "RESTORE2_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE2_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$CSS.orig"

# restored baseline must be green again
leg "" restored
echo "WORKTREE_DIRTY=$(git status --porcelain | wc -l)" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
