#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
L=/tmp/rd/determinism-probe.log
: > "$L"
cd "$WT" || exit 3
D=rust/tools/api-surface-diff.py
ART=rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json
cp "$D" /tmp/rd/differ-pinned.py || exit 4
{
echo "=== pinned version, full traceback tail ==="
python3 "$D" --determinism-check "$ART" 2>&1 | tail -14
git show "HEAD:$D" > "$D" || exit 5
echo "=== HEAD version (blob below) ==="
git hash-object "$D"
python3 "$D" --determinism-check "$ART" 2>&1 | tail -14
cp /tmp/rd/differ-pinned.py "$D"
cmp -s "$D" /tmp/rd/differ-pinned.py && echo "RESTORED_IDENTICAL=1" || echo "RESTORED_IDENTICAL=0"
echo "=== pinned version against the batchU artifact (139 rows) ==="
python3 "$D" --determinism-check rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json 2>&1 | tail -4
echo "DETPROBE_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >> "$L" 2>&1
