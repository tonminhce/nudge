#!/bin/sh
# Proves the two settings-leaf pins bite, on this tip, in the lane's own target dir at -j 1.
#
# flip 1 restores the substitution the reference measurement refuted (an unknown leaf falls back to the
#   first allowed section) — the contract test must go red while everything still compiles.
# flip 2 makes the not-found branch unreachable without deleting the closure (an unused closure is a
#   warning, and clippy runs with -D warnings) — the source-shape pin must go red.
# Each flip is verified landed by a grep count BEFORE the leg runs, and the file is restored and compared
# byte-for-byte afterwards.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
cd "$REPO/rust"
LOG=/tmp/fui-settings-flip
: > "$LOG.txt"
SRC=crates/front-app/src/settings.rs

leg() {
  sh -c "cargo test -j 1 -p nudge-front-app --bins $1" > "$LOG-$2.log" 2>&1
  RC=$?
  RES=$(grep -c "^test result:" "$LOG-$2.log")
  RUN=$(grep -c "^running " "$LOG-$2.log")
  OK=$(grep "^test result:" "$LOG-$2.log" | grep -oE "[0-9]+ passed" | awk '{s+=$1} END{print s+0}')
  BAD=$(grep -c "^test .* \.\.\. FAILED" "$LOG-$2.log")
  echo "$2 rc=$RC running=$RUN results=$RES passed=$OK failed=$BAD" | tee -a "$LOG.txt"
  grep "^test .* \.\.\. FAILED" "$LOG-$2.log" | head -3 | sed 's/^/   /' | tee -a "$LOG.txt"
}

echo "TIP=$(git rev-parse --short HEAD) SRC_MTIME=$(stat -f %Sm -t '%F %T' $SRC)" | tee -a "$LOG.txt"
cp "$SRC" "$SRC.orig"

leg "settings::" baseline

python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
old = "    parse_settings_section(rest).filter(|section| section_allowed(*section, permissions, config))\n}"
assert s.count(old) == 1, s.count(old)
new = ("    parse_settings_section(rest)\n"
       "        .filter(|section| section_allowed(*section, permissions, config))\n"
       "        .or_else(|| allowed_settings_sections(permissions, config).first().copied())\n"
       "}")
open(p, 'w', encoding='utf-8').write(s.replace(old, new))
print("FLIP1_LANDED")
PY
echo "or_else_now=$(grep -c 'or_else(|| allowed_settings_sections' $SRC)" | tee -a "$LOG.txt"
leg "settings::tests::a_denied_or_unknown_leaf" flip1
cp "$SRC.orig" "$SRC"
cmp -s "$SRC" "$SRC.orig" && echo "RESTORE1_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE1_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"

python3 - "$SRC" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
head, sep, tail = s.partition("#[cfg(test)]")
old = "} else if unresolvable_leaf() {"
# The literal occurs twice in the file: once in the product branch and once inside the pin that reads it.
# The first version of this flip asserted a single occurrence, the assert failed, the edit never landed, and
# the leg came back green on an untouched file — a non-landing edit is an instrument event, not a proof.
assert sep, "no test module marker"
assert head.count(old) == 1, head.count(old)
open(p, 'w', encoding='utf-8').write(head.replace(old, "} else if unresolvable_leaf() && false {") + sep + tail)
print("FLIP2_LANDED head_count=1")
PY
echo "branch_now=$(grep -c 'unresolvable_leaf() && false' $SRC)" | tee -a "$LOG.txt"
leg "settings::tests::an_unresolved_settings_leaf" flip2
cp "$SRC.orig" "$SRC"
cmp -s "$SRC" "$SRC.orig" && echo "RESTORE2_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE2_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$SRC.orig"

leg "settings::" restored
echo "WORKTREE_DIRTY=$(git status --porcelain | wc -l | tr -d ' ')" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
