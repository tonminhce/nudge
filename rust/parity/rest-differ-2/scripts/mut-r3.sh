#!/bin/sh
# r3 alone, paren-balanced: a diverging coercion control must still render as divergence.
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=$WT/rust/tools/api-surface-diff.py
LOG=/tmp/rd/mut-render-r3.log
: > "$LOG"
cp "$D" /tmp/rd/differ-before-r3.py
echo "BEFORE_HASH=$(shasum -a 256 "$D" | cut -c1-16)" >> "$LOG"
python3 - >> "$LOG" 2>&1 <<'PY'
path = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py"
src = open(path).read()
old = '''else "DIVERGED (%s)" % "; ".join(
                    "%s: %s" % (e["name"], e["axis"])
                    for e in ((coercion.get("control") or {}).get("legs") or [])
                    if e["axis"] is not None)),'''
new = 'else "agreement on both sides"),'
n = src.count(old)
if n != 1:
    print("MUTANT_NOT_APPLIED anchor_occurrences=%d" % n)
    raise SystemExit(3)
open(path, "w").write(src.replace(old, new))
print("MUTANT_APPLIED_OK")
PY
python3 -c "import ast; ast.parse(open('$D').read()); print('SYNTAX_OK')" >> "$LOG" 2>&1
python3 "$D" --differ-fidelity-selftest > /tmp/rd/mr-r3b.log 2>&1
echo "r3b RC=$?" >> "$LOG"
echo "r3b NAMED_FAILS=$(grep -c '^FAIL fidelity:' /tmp/rd/mr-r3b.log)" >> "$LOG"
grep '^FAIL fidelity:' /tmp/rd/mr-r3b.log >> "$LOG"
cp /tmp/rd/differ-before-r3.py "$D"
cmp -s /tmp/rd/differ-before-r3.py "$D" && echo "RESTORED_IDENTICAL=1" >> "$LOG" || echo "RESTORED_IDENTICAL=0" >> "$LOG"
python3 "$D" --differ-fidelity-selftest > /tmp/rd/mr-r3b-green.log 2>&1
echo "GREEN_RC=$?" >> "$LOG"
