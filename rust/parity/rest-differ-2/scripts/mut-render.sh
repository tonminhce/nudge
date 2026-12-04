#!/bin/sh
# Mutant battery for the render-ledger regression pin inside --differ-fidelity-selftest.
# Applies each mutant in place, runs the selftest, restores byte-exact (hash-proven).
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=$WT/rust/tools/api-surface-diff.py
LOG=/tmp/rd/mut-render.log
: > "$LOG"
cp "$D" /tmp/rd/differ-before-render-mut.py
echo "BEFORE_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"

patch_it() {
  MUT_OLD=$1 MUT_NEW=$2 python3 - >> "$LOG" 2>&1 <<'PY'
import os
path = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py"
src = open(path).read()
old, new = os.environ["MUT_OLD"], os.environ["MUT_NEW"]
n = src.count(old)
if n != 1:
    print("MUTANT_NOT_APPLIED anchor_occurrences=%d" % n)
    raise SystemExit(3)
open(path, "w").write(src.replace(old, new))
print("MUTANT_APPLIED_OK")
PY
}

run_case() {
  name=$1
  patch_it "$2" "$3"
  python3 "$D" --differ-fidelity-selftest > "/tmp/rd/mr-$name.log" 2>&1
  echo "=== $name RC=$?" >> "$LOG"
  echo "$name NAMED_FAILS=$(grep -c '^  FAIL' "/tmp/rd/mr-$name.log")" >> "$LOG"
  grep "render_ledger raised\|renders without the clause\|unfilled\|coercion and .* framing paragraph" \
    "/tmp/rd/mr-$name.log" >> "$LOG" 2>&1
  cp /tmp/rd/differ-before-render-mut.py "$D"
  echo "$name RESTORED=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"
}

# r1: re-introduce the shipped arity bug (two placeholders, one argument).
run_case r1-arity '"Variable coercion: %s" % (' '"Variable coercion: %s. %s" % ('
# r2: drop the "no coercion block" branch so an absent block renders as a numeric claim.
run_case r2-absent-branch 'if not coercion else' 'if False else'
# r3: a diverging control renders as agreement.
run_case r3-diverged-clause 'else "DIVERGED (%s)" % "; ".join(
                    "%s: %s" % (e["name"], e["axis"])
                    for e in ((coercion.get("control") or {}).get("legs") or [])
                    if e["axis"] is not None)),' 'else "agree on both sides",'

echo "AFTER_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"
cmp -s /tmp/rd/differ-before-render-mut.py "$D" && echo "RESTORED_IDENTICAL=1" >> "$LOG" || echo "RESTORED_IDENTICAL=0" >> "$LOG"
python3 "$D" --differ-fidelity-selftest > /tmp/rd/mr-green.log 2>&1
echo "GREEN_RC=$?" >> "$LOG"
