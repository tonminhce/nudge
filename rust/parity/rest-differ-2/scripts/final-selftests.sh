#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
L=/tmp/rd/final-selftests.log
: > "$L"
cd "$WT" || exit 3
D=rust/tools/api-surface-diff.py
say() { echo "$1=$2" >> "$L"; }
{
echo "=== the two added lines containing add( ==="
git diff HEAD -- "$D" | grep '^+' | grep 'add('
echo "=== any new row-emitting add(\"...\") call? ==="
git diff HEAD -- "$D" | grep '^+' | grep -E '^\+\s+(if |)add\("' | head -5
echo "(none above means no new row)"
} >> "$L" 2>&1
for flag in route-selftest dispatch-clear-selftest differ-fidelity-selftest batch-route-selftest enum-selftest deprecation-selftest; do
  python3 "$D" "--$flag" > "/tmp/rd/fs-$flag.log" 2>&1
  rc=$?
  say "${flag}_RC" "$rc"
  say "${flag}_FAILS" "$(grep -c '^FAIL' "/tmp/rd/fs-$flag.log")"
  tail -2 "/tmp/rd/fs-$flag.log" | sed "s|^|  ${flag} |" >> "$L"
done
python3 "$D" --determinism-check rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json > /tmp/rd/fs-determinism.log 2>&1
say "determinism-check_RC" "$?"
tail -2 /tmp/rd/fs-determinism.log | sed 's|^|  determinism |' >> "$L"
say "DIFFER_VS_HEAD=$(git diff --numstat HEAD -- "$D" | tr -s ' ')"
say "FINAL_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
