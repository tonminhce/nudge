#!/bin/sh
# Proves the last-layer token pin bites. Two flips, each changing ONE requirement:
#   flip1 — the served asset sheet (front-app/assets/tokens-light.css) back to the int32 ceiling
#   flip2 — the token table entry the sheet is generated from (LIGHT_TOKENS)
# A flipped file must restore byte-identical, and each red must name the pin with a real `test result:` line.
# Low footprint: -j 1 in the lane's own target dir, so it can run beside a live gate harness.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
export CARGO_BUILD_JOBS=1
cd "$REPO/rust" || exit 3
LOG=/tmp/fui-token-flip
: > "$LOG.txt"
asset=crates/front-app/assets/tokens-light.css
table=crates/front-ui/src/tokens/generated.rs
PIN=tokens::tests::the_last_layer_token_matches_the_value_the_reference_serves

# Cargo output is streamed to this task's stdout AND kept per leg: a background job that goes silent for a
# whole compile gets reaped mid-flip, which leaves the flipped file in the tree. The rc is written to a side
# file because a pipeline would otherwise report tee's status, not cargo's.
leg() {
  sh -c "cargo test -j 1 -p nudge-front-ui $1 2>&1; echo RC=\$? > $LOG-$2.rc" | tee "$LOG-$2.log"
  RC=$(sed -n 's/^RC=//p' "$LOG-$2.rc" | tail -1)
  [ -n "$RC" ] || RC=nostamp
  RUN=$(grep -c "^running " "$LOG-$2.log")
  RES=$(grep -c "^test result:" "$LOG-$2.log")
  BAD=$(grep -c "^test .* \.\.\. FAILED" "$LOG-$2.log")
  NAMES=$(grep "^test .* \.\.\. FAILED" "$LOG-$2.log" | head -4 | tr '\n' ',')
  CENSUS=$(grep -c '^test ' "$LOG-$2.log")
  RLINE=$(grep '^test result:' "$LOG-$2.log" | head -1)
  echo "$2 rc=$RC running=$RUN results=$RES census=$CENSUS failed=$BAD failed_names=${NAMES:-none}" | tee -a "$LOG.txt"
  echo "   $RLINE" | tee -a "$LOG.txt"
  grep -E '^error(\[|:)' "$LOG-$2.log" | head -2 | sed 's/^/   build: /' | tee -a "$LOG.txt"
}

echo "TIP=$(git rev-parse --short HEAD) $(date -u +%Y-%m-%dT%H:%M:%SZ)" | tee -a "$LOG.txt"
cp "$asset" "$asset.orig"
cp "$table" "$table.orig"
# A killed run must not leave a flipped file behind: the first attempt was stopped between flip1 and its
# restore, and the asset sheet sat at the int32 ceiling (which is HEAD's value, so `git status` showed the
# file as CLEAN — the edit looked reverted when it was the flip that persisted).
trap 'cp "$asset.orig" "$asset" 2>/dev/null; cp "$table.orig" "$table" 2>/dev/null; rm -f "$asset.orig" "$table.orig"; echo INTERRUPTED_RESTORED' INT TERM

leg "" baseline

python3 - "$asset" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
old = "--t-last-layer-z-index: 2147480000;"
assert s.count(old) == 1, s.count(old)
open(p, "w", encoding="utf-8").write(s.replace(old, "--t-last-layer-z-index: 2147483647;"))
print("FLIP1_LANDED asset_sheet_only")
PY
grep -c '2147483647' "$asset" | sed 's/^/asset_ceiling_now=/' | tee -a "$LOG.txt"
leg "$PIN" flip1
cp "$asset.orig" "$asset"
cmp -s "$asset" "$asset.orig" && echo "RESTORE1_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE1_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"

python3 - "$table" <<'PY'
import sys
p = sys.argv[1]
s = open(p, encoding="utf-8").read()
old = '("--t-last-layer-z-index", " 2147480000"),'
assert s.count(old) == 2, s.count(old)
# Only the LIGHT table entry: the same file holds both schemes, so the flip is the first occurrence, which is
# the light block. The value flips; the line count does not, so the test census stays identical.
open(p, "w", encoding="utf-8").write(s.replace(old, '("--t-last-layer-z-index", " 2147483647"),', 1))
print("FLIP2_LANDED light_table_entry_only")
PY
grep -c '2147483647' "$table" | sed 's/^/table_ceiling_now=/' | tee -a "$LOG.txt"
leg "$PIN" flip2
cp "$table.orig" "$table"
cmp -s "$table" "$table.orig" && echo "RESTORE2_BYTE_IDENTICAL=1" | tee -a "$LOG.txt" || echo "RESTORE2_BYTE_IDENTICAL=0" | tee -a "$LOG.txt"
rm -f "$asset.orig" "$table.orig"

leg "" restored
echo "WORKTREE_DIRTY=$(cd "$REPO" && git status --porcelain | wc -l | tr -d ' ')" | tee -a "$LOG.txt"
echo "ALL_DONE" | tee -a "$LOG.txt"
