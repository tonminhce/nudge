#!/bin/sh
# #253 battery: reintroduce the phantom base, void the denominator, void the root-handler proof.
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=rust/tools/api-surface-diff.py
LOG=/tmp/rd/mut-253.log
: > "$LOG"
cd "$WT" || exit 3
cp "$D" /tmp/rd/pristine-253.py || exit 4
say() { echo "$1=$2" >> "$LOG"; }

run_flags() {
  label="$1"
  for flag in route-selftest dispatch-clear-selftest differ-fidelity-selftest batch-route-selftest; do
    out="/tmp/rd/m253-$label-$flag.log"
    python3 "$D" "--$flag" > "$out" 2>&1
    rc=$?
    say "${label}_${flag}_RC" "$rc"
    say "${label}_${flag}_FAILS" "$(grep -c '^FAIL' "$out")"
    grep '^FAIL' "$out" | head -3 | sed "s/^/  ${label} ${flag} /" >> "$LOG"
  done
  cp /tmp/rd/pristine-253.py "$D"
}

run_flags BASELINE

# N1: the pre-#253 harvest - register every controller base as a route regardless of handlers.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''        for verb, args in _HTTP_VERB_DEC_RE.findall(source):'''
assert old in s
new='''        for base in bases:
            raw = "/" + "/".join(part for part in (prefix.strip("/"), base) if part)
            out.setdefault(re.sub(r"/+", "/", raw), {"file": short, "methods": set(),
                                                     "templated": False, "declared": raw})
''' + old
open(p,"w").write(s.replace(old,new,1))
PY
run_flags N1-phantom-reintroduced

# N2: the denominator assertion is the only thing standing between a shrunk scan and a green run.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''        check("controller-bases-are-harvested-from-the-tree", len(base_paths) >= 20, True)'''
assert old in s
open(p,"w").write(s.replace(old,'''        check("controller-bases-are-harvested-from-the-tree", len(base_paths) >= 1000000, True)''',1))
PY
run_flags N2-denominator-fires

# N3: every verb counts as a base handler, so no base is handler-less and the control voids itself.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
import re
line = [l for l in s.splitlines() if "EMPTY_ARG_VERB_DEC_RE = re.compile" in l][0]
end = s.index("\n", s.index(line))
tail = s[end+1:s.index("\n", end+1)]
assert "_EMPTY_ARG_VERB_DEC_RE" in s and tail.strip().startswith('r"@')
open(p,"w").write(s.replace(line + "\n" + tail,
    line + "\n" + '    r"@(Get|Post|Put|Patch|Delete|All|Head)\\s*\\(")', 1))
PY
run_flags N3-control-voided

# N4: the root-handler evidence is destroyed, so a harvested base is no longer explained by a handler.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
line = [l for l in s.splitlines() if "EMPTY_ARG_VERB_DEC_RE = re.compile" in l][0]
end = s.index("\n", s.index(line))
tail = s[end+1:s.index("\n", end+1)]
assert tail.strip().startswith('r"@')
open(p,"w").write(s.replace(line + "\n" + tail,
    line + "\n" + '    r"@(Get|Post|Put|Patch|Delete|All|Head)\\s*\\(\\s*NEVERMATCHES\\s*\\)")', 1))
PY
run_flags N4-root-handler-blind

cmp -s "$D" /tmp/rd/pristine-253.py && say RESTORED_IDENTICAL 1 || say RESTORED_IDENTICAL 0
for flag in route-selftest dispatch-clear-selftest differ-fidelity-selftest batch-route-selftest; do
  python3 "$D" "--$flag" > "/tmp/rd/m253-final-$flag.log" 2>&1
  say "FINAL_${flag}_RC" "$?"
done
say "DIFFER_VS_HEAD_NUMSTAT=$(git diff --numstat HEAD -- "$D" | tr -s ' ')"
say BATTERY_DONE="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
