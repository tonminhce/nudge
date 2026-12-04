#!/bin/sh
# #287 flip battery v2: rule mutants (D1-D8) + integration mutants (D9-D13) against the new pins.
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
D=rust/tools/api-surface-diff.py
LOG=/tmp/rd/mut-287b.log
: > "$LOG"
cd "$WT" || exit 3
say() { echo "$1=$2" >> "$LOG"; }

run_flags() {
  label="$1"
  for flag in dispatch-clear-selftest differ-fidelity-selftest; do
    out="/tmp/rd/m287b-$label-$flag.log"
    python3 "$D" "--$flag" > "$out" 2>&1
    rc=$?
    say "${label}_${flag}_RC" "$rc"
    say "${label}_${flag}_FAILS" "$(grep -c '^FAIL' "$out")"
    grep '^FAIL' "$out" | head -2 | sed "s/^/  ${label} ${flag} /" >> "$LOG"
  done
  cp /tmp/rd/pristine-287.py "$D"
}

# apply the committed (pinned) version as the pristine baseline for this battery
cp "$D" /tmp/rd/pristine-287.py || exit 4
say "PRISTINE_SHA=$(git hash-object "$D")"
run_flags BASELINE

mut() { python3 - "$@"; }

# D1 the release condition accepts any handler answer
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if clears and control_clears:
        return "covered"
    return "gap"'''
assert old in s; open(p,"w").write(s.replace(old,'    return "covered"',1))
PY
run_flags D1-any-answer-clears

# D2 no status-class comparison
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if (ref_status >= 400) != (port_status >= 400):
        return False, "status class ref=%s port=%s" % (ref_status, port_status), detail'''
assert old in s; open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D2-no-status-class

# D3 no error-code equality
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if ref_status >= 400 and ref_status != port_status:
        return False, "status code ref=%s port=%s" % (ref_status, port_status), detail'''
assert old in s; open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D3-no-error-code

# D4 no envelope comparison
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if ref_keys != port_keys:
        return False, "envelope ref=%s port=%s" % (detail["refShape"], detail["portShape"]), detail'''
assert old in s; open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D4-no-envelope

# D5 truncated error head clears
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if ref_status >= 400 and (not ref_closed or not port_closed):'''
assert old in s; open(p,"w").write(s.replace(old,'    if False:',1))
PY
run_flags D5-truncated-error-clears

# D6 control ignored
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''def dispatch_clear_outcome(clears, control_clears):'''
assert old in s
open(p,"w").write(s.replace(old,'''def dispatch_clear_outcome(clears, control_clears):
    control_clears = True''',1))
PY
run_flags D6-control-ignored

# D7 record catch-all counts as served
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if RECORD_UNKNOWN_OBJECT.search(body or ""):
        return False, "record-catch-all"'''
assert old in s; open(p,"w").write(s.replace(old,"    pass",1))
PY
run_flags D7-catchall-served

# D8 bodyless counts as served
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''    if _is_bodyless(status, body):
        return False, "bodyless-no-evidence"
    if is_spa_shell(body):'''
assert old in s
open(p,"w").write(s.replace(old,'''    if False:
        return False, "bodyless-no-evidence"
    if is_spa_shell(body):''',1))
PY
run_flags D8-bodyless-served

# D9 the release site stops consulting the rule
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''            if dispatch_clear_outcome(clears, dispatch_control["clears"]) == "covered":'''
assert old in s; open(p,"w").write(s.replace(old,'            if served:',1))
PY
run_flags D9-release-ignores-rule

# D10 the served guard is dropped at the release site
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''        if served or static_dispatch:'''
assert old in s; open(p,"w").write(s.replace(old,'        if True:',1))
PY
run_flags D10-no-served-guard

# D11 the gap bucket is never filled
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''            dispatch_gaps.append(record)'''
assert old in s; open(p,"w").write(s.replace(old,'            pass',1))
PY
run_flags D11-no-gap-record

# D12 the verdict is computed over a body the leg did not probe
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''            clears, axis, detail = dispatch_clear_verdict(ref_status, ref_body,
                                                         port_status, port_body)'''
assert old in s
open(p,"w").write(s.replace(old,'''            clears, axis, detail = dispatch_clear_verdict(ref_status, "",
                                                         port_status, port_body)''',1))
PY
run_flags D12-verdict-input

# D13 a covered path is recorded but not released
mut <<'PY'
p="rust/tools/api-surface-diff.py"; s=open(p).read()
old='''                dispatch_covered.append(record)
                continue'''
assert old in s; open(p,"w").write(s.replace(old,'                dispatch_covered.append(record)',1))
PY
run_flags D13-no-continue

cmp -s "$D" /tmp/rd/pristine-287.py && say RESTORED_IDENTICAL 1 || say RESTORED_IDENTICAL 0
for flag in dispatch-clear-selftest differ-fidelity-selftest route-selftest batch-route-selftest; do
  python3 "$D" "--$flag" > "/tmp/rd/m287b-final-$flag.log" 2>&1
  say "FINAL_${flag}_RC" "$?"
done
git -C "$WT" status --porcelain "$D" > /tmp/rd/m287b-dirty.txt 2>&1
say "DIFFER_DIRTY_LINES=$(wc -l < /tmp/rd/m287b-dirty.txt | tr -d ' ')"
say "DIFFER_VS_HEAD_NUMSTAT=$(git diff --numstat HEAD -- "$D" | tr -s ' ')"
say BATTERY_DONE="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
