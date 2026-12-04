#!/bin/sh
# #287 flip battery: mutate the clearing rule, prove which selftest names it, restore byte-exact.
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=rust/tools/api-surface-diff.py
LOG=/tmp/rd/mut-287.log
: > "$LOG"
cd "$WT" || exit 3
cp "$D" /tmp/rd/pristine-287.py || exit 4
say() { echo "$1=$2" >> "$LOG"; }

run_flags() {
  label="$1"
  for flag in dispatch-clear-selftest differ-fidelity-selftest route-selftest batch-route-selftest; do
    out="/tmp/rd/m287-$label-$flag.log"
    python3 "$D" "--$flag" > "$out" 2>&1
    rc=$?
    fails=$(grep -c '^FAIL' "$out")
    say "${label}_${flag}_RC" "$rc"
    say "${label}_${flag}_FAILS" "$fails"
    grep '^FAIL' "$out" | head -3 | sed "s/^/  ${label} ${flag} /" >> "$LOG"
  done
  cp /tmp/rd/pristine-287.py "$D"
}

run_flags BASELINE

# D1: the release condition accepts any handler answer (the pre-#287 rule).
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if clears and control_clears:
        return "covered"
    return "gap"'''
new='''    return "covered"'''
assert old in s
open(p,"w").write(s.replace(old,new,1))
PY
run_flags D1-any-answer-clears

# D2: drop the status-class comparison.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if (ref_status >= 400) != (port_status >= 400):
        return False, "status class ref=%s port=%s" % (ref_status, port_status), detail'''
assert old in s
open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D2-no-status-class

# D3: drop the exact error-code equality.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if ref_status >= 400 and ref_status != port_status:
        return False, "status code ref=%s port=%s" % (ref_status, port_status), detail'''
assert old in s
open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D3-no-error-code

# D4: drop the envelope key-set comparison.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if ref_keys != port_keys:
        return False, "envelope ref=%s port=%s" % (detail["refShape"], detail["portShape"]), detail'''
assert old in s
open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D4-no-envelope

# D5: let a truncated error head clear.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if ref_status >= 400 and (not ref_closed or not port_closed):
        return False, "error head truncated before the root closed ref=%s port=%s" % ('''
assert old in s
open(p,"w").write(s.replace(old,'''    if False:
        return False, "error head truncated before the root closed ref=%s port=%s" % (''',1))
PY
run_flags D5-truncated-error-clears

# D6: ignore the neutral control.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''def dispatch_clear_outcome(clears, control_clears):'''
assert old in s
open(p,"w").write(s.replace(old,'''def dispatch_clear_outcome(clears, control_clears):
    control_clears = True''',1))
PY
run_flags D6-control-ignored

# D7: the record catch-all refusal counts as a served handler.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if RECORD_UNKNOWN_OBJECT.search(body or ""):
        return False, "record-catch-all"'''
assert old in s
open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D7-catchall-served

# D8: a bodyless answer counts as served.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''    if _is_bodyless(status, body):
        return False, "bodyless-no-evidence"
    if is_spa_shell(body):
        return False, "spa-shell"
    if _is_cannot_route(status, body):
        return False, "cannot-route"
    if RECORD_UNKNOWN_OBJECT.search(body or ""):'''
assert old in s
new='''    if is_spa_shell(body):
        return False, "spa-shell"
    if _is_cannot_route(status, body):
        return False, "cannot-route"
    if False:'''
open(p,"w").write(s.replace(old,new,1))
PY
run_flags D8-bodyless-served

# D9: the integration site stops consulting the rule (release on any handler answer).
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''            if dispatch_clear_outcome(clears, dispatch_control["clears"]) == "covered":'''
assert old in s
open(p,"w").write(s.replace(old,'''            if served:''',1))
PY
run_flags D9-release-ignores-rule

# D10: the integration guard stops requiring a specific handler at all.
python3 - <<'PY'
p="rust/tools/api-surface-diff.py"
s=open(p).read()
old='''        if served or static_dispatch:'''
assert old in s
open(p,"w").write(s.replace(old,'''        if True:''',1))
PY
run_flags D10-no-served-guard

cmp -s "$D" /tmp/rd/pristine-287.py && say RESTORED_IDENTICAL 1 || say RESTORED_IDENTICAL 0
say "BATTERY_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
