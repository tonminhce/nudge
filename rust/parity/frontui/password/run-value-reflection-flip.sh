#!/bin/sh
# Proves the value-reflection pin bites: putting the mount-time empty attribute back must redden it.
# The reference's controlled email input carries the typed address in attributes.value; the port's carried
# the empty string written at mount (ui-parity-diff.md, password / input-value-reflection).
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
cd "$REPO/rust"
LOG=/tmp/fui-value-flip
: > "$LOG.txt"
SRC=crates/front-app/src/auth.rs
PIN=the_email_input_reflects_the_typed_value_onto_its_attribute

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

python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = '                                    attr:value=move || email.get()\n'
assert s.count(old) == 1, s.count(old)
open(p, 'w', encoding='utf-8').write(s.replace(old, '                                    value=""\n'))
print("FLIP_LANDED")
PY
grep -c 'attr:value=move || email.get()' "$SRC" | sed 's/^/attr_value_now=/' | tee -a "$LOG.txt"
leg "" flip
cp "$SRC.orig" "$SRC"
cmp -s "$SRC" "$SRC.orig" && echo "RESTORE_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$SRC.orig"

leg "" restored
echo "WORKTREE_DIRTY=$(git status --porcelain | wc -l | tr -d ' ')" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
