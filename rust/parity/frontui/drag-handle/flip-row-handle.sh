#!/bin/sh
# Proves the rewritten CC-11 pin bites on two independent legs: putting the sortable marker back on the row
# drag cell must redden it, and taking the draggable role off the row grip must redden it too. Each leg
# restores with cmp -s against the pre-flip copy, so a red that survives the restore is a broken run, not a
# verdict. -j 1 in the lane's own target dir; the canonical gate's rust/target is never touched.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
cd "$REPO/rust"
LOG=/tmp/fui-rowhandle-flip
: > "$LOG.txt"
SRC=crates/front-app/src/record_index.rs
PIN=the_record_row_drag_cell_stays_bare_and_its_grip_is_the_handle

leg() {
  sh -c "cargo test -j 1 -p nudge-front-app --bins $1" > "$LOG-$2.log" 2>&1
  RC=$?
  RES=$(grep -c "^test result:" "$LOG-$2.log")
  RUN=$(grep -c "^running " "$LOG-$2.log")
  OK=$(grep "^test result:" "$LOG-$2.log" | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
  NAME=$(grep -oE "^test [a-z_:]*$PIN[a-z_]* \.\.\. (ok|FAILED)" "$LOG-$2.log" | head -1)
  echo "$2 rc=$RC running=$RUN results=$RES passed=$OK named=${NAME:-none}" | tee -a "$LOG.txt"
}

echo "TIP=$(git rev-parse --short HEAD) SRC_MTIME=$(stat -f %Sm -t '%F %T' $SRC)" | tee -a "$LOG.txt"
cp "$SRC" "$SRC.orig"

leg "" baseline

# flip 1: the marker goes back onto the row drag cell (the shape the reference does not have)
python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = '                class="cell-drag table-cell record-table-column-drag-and-drop"\n'
assert s.count(old) == 1, s.count(old)
open(p, 'w', encoding='utf-8').write(s.replace(old, old + '                data-dnd-sortable-handle="true"\n'))
print("FLIP1_LANDED")
PY
grep -c 'data-dnd-sortable-handle="true"' "$SRC" | sed 's/^/row_marker_now=/' | tee -a "$LOG.txt"
leg "" flip1
cp "$SRC.orig" "$SRC"
cmp -s "$SRC" "$SRC.orig" && echo "RESTORE1_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE1_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"

# flip 2: the grip loses its draggable role description (proves the grip legs of the pin are load-bearing)
python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = '                    class="record-row-grip"\n                    tabindex="0"\n                    role="button"\n                    aria-roledescription="draggable"\n'
assert s.count(old) == 1, s.count(old)
new = '                    class="record-row-grip"\n                    tabindex="0"\n                    role="button"\n'
open(p, 'w', encoding='utf-8').write(s.replace(old, new))
print("FLIP2_LANDED")
PY
grep -c 'aria-roledescription="draggable"' "$SRC" | sed 's/^/grip_draggable_now=/' | tee -a "$LOG.txt"
leg "" flip2
cp "$SRC.orig" "$SRC"
cmp -s "$SRC" "$SRC.orig" && echo "RESTORE2_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE2_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$SRC.orig"

leg "" restored
echo "WORKTREE_DIRTY=$(git status --porcelain | wc -l | tr -d ' ')" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
