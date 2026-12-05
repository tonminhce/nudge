#!/bin/sh
# Proves the two CC-13 tabindex pins bite on this tip: each flip removes ONE requirement from the product
# half, the named pin must go red with a real `test result:` line, and the file must restore byte-identical.
# Low-footprint by design (-j 1, the lane's own target dir) so it can run beside a live gate harness.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
export CARGO_BUILD_JOBS=1
cd "$REPO/rust" || exit 3
LOG=/tmp/fui-tabindex-flip
: > "$LOG.txt"

lay=crates/front-app/src/layout.rs
rec=crates/front-app/src/record_index.rs

leg() {
  sh -c "cargo test -j 1 -p nudge-front-app --bins $1" > "$LOG-$2.log" 2>&1
  RC=$?
  RUN=$(grep -c "^running " "$LOG-$2.log")
  RES=$(grep -c "^test result:" "$LOG-$2.log")
  BAD=$(grep -c "^test .* \.\.\. FAILED" "$LOG-$2.log")
  # The census the leg actually saw. A flipped build that silently stops compiling the test module reports
  # `ok. 0 passed; 0 failed; N filtered out` with a smaller N — that is a non-decisive leg, not a pass.
  TOTAL=$(grep -E '^test result:' "$LOG-$2.log" | head -1 | sed -E 's/.*ok\. [0-9]+ passed; [0-9]+ failed; [0-9]+ ignored; [0-9]+ measured; ([0-9]+) filtered out.*/\1/;s/.*([0-9]+) passed.*/\1/' | head -1)
  SELECTED=$(grep -E '^test result:' "$LOG-$2.log" | head -1 | grep -oE '[0-9]+ (passed|failed)' | head -2 | tr '\n' ' ')
  echo "$2 rc=$RC running=$RUN results=$RES failed=$BAD census=${TOTAL:-?} selected=${SELECTED:-none}" | tee -a "$LOG.txt"
  grep -E 'never used|never constructed' "$LOG-$2.log" | head -2 | sed 's/^/   warn: /' | tee -a "$LOG.txt"
  grep "^test .* \.\.\. FAILED" "$LOG-$2.log" | head -2 | sed 's/^/   /' | tee -a "$LOG.txt"
}

echo "TIP=$(git rev-parse --short HEAD) $(date -u +%Y-%m-%dT%H:%M:%SZ)" | tee -a "$LOG.txt"
cp "$lay" "$lay.orig"
cp "$rec" "$rec.orig"

leg layout::tests::every_search_trigger baseline

python3 - "$lay" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
head, sep, tail = s.partition("#[cfg(test)]")
old = 'class="global-search" tabindex="0"'
assert sep, "no test module marker"
assert head.count(old) == 1, head.count(old)
open(p, 'w', encoding='utf-8').write(head.replace(old, 'class="global-search"') + sep + tail)
print("FLIP1_LANDED")
PY
grep -c 'class="global-search" tabindex' "$lay" | sed 's/^/search_tabindex_now=/' | tee -a "$LOG.txt"
leg layout::tests::every_search_trigger flip1
cp "$lay.orig" "$lay"
cmp -s "$lay" "$lay.orig" && echo "RESTORE1_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE1_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"

python3 - "$rec" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
head, sep, tail = s.partition("#[cfg(test)]")
old = 'class="record-title-kebab"\n            aria-label="Command Menu"\n            tabindex="0"\n'
assert sep, "no test module marker"
assert head.count(old) == 1, head.count(old)
# The first version of this flip DELETED the tabindex line. The leg came back green, and the reason was in
# the build, not the assertion: the flipped compile emitted three dead-code warnings for record_index items
# the tests use and reported 456 tests where the unflipped binary has 542, so the pin never ran. Flipping the
# VALUE keeps the file's line count and the module census identical, so a red can only come from the pin.
open(p, 'w', encoding='utf-8').write(head.replace(old, old.replace('tabindex="0"', 'tabindex="-1"')) + sep + tail)
print("FLIP2_LANDED value_flip_only")
PY
python3 - "$rec" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding='utf-8').read()
head = s.partition("#[cfg(test)]")[0]
i = head.find('class="record-title-kebab"')
print("kebab_tag_head=", repr(head[i:i + 120]))
print("product_lines=", head.count(chr(10)))
PY
leg record_index::tests::the_command_menu_kebab flip2
grep -E '^test result:' "$LOG-flip2.log" | sed 's/^/flip2_results=/' | tee -a "$LOG.txt"
cp "$rec.orig" "$rec"
cmp -s "$rec" "$rec.orig" && echo "RESTORE2_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE2_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$lay.orig" "$rec.orig"

leg "" restored
echo "WORKTREE_DIRTY=$(cd "$REPO" && git status --porcelain | wc -l | tr -d ' ')" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
