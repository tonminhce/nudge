#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
L=/tmp/rd/selfanchor.log
: > "$L"
cd "$WT" || exit 3
D=rust/tools/api-surface-diff.py
{
echo "=== hardcoded api-surface-diff.py:<number> literals ==="
grep -n 'api-surface-diff\.py:[0-9]' "$D" | head -20
echo "=== dynamic self-anchors ==="
grep -n 'co_firstlineno\|__file__' "$D" | head -12
echo "=== did my diff add any row-emitting call or change row text? ==="
git diff HEAD -- "$D" | grep '^+' | grep -c 'add(' 
echo "added_lines_total=$(git diff --numstat HEAD -- "$D")"
echo "=== anchors that cite this file at measure time ==="
grep -n 'rust/tools/api-surface-diff\.py:%' "$D" | head -8
echo "=== current REF_SCAN_ANCHOR value resolved at import ==="
python3 - "$D" <<'PY'
import importlib.machinery, importlib.util, sys
spec = importlib.util.spec_from_loader("asd", importlib.machinery.SourceFileLoader("asd", sys.argv[1]))
m = importlib.util.module_from_spec(spec); sys.modules["asd"] = m; spec.loader.exec_module(m)
print("REF_SCAN_ANCHOR=%s" % m.REF_SCAN_ANCHOR)
print("COERCION_ANCHOR=%s" % (m.coercion_anchor("float-at-first") if hasattr(m, "coercion_anchor") else "n/a"))
PY
echo "SELFANCHOR_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >> "$L" 2>&1
