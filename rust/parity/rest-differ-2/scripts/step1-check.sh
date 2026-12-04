#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
LOG=/tmp/rd/step1-check.log
: > "$LOG"
cd "$WT" || exit 9
echo "HEAD=$(git rev-parse --short HEAD) BRANCH=$(git rev-parse --abbrev-ref HEAD)" >> "$LOG"
echo "ORIGIN_MAIN_LOCAL=$(git rev-parse --short origin/main 2>/dev/null)" >> "$LOG"
echo "ORIGIN_MAIN_REMOTE=$(git ls-remote origin refs/heads/main | cut -c1-12)" >> "$LOG"
echo "ORIGIN_FEATURE=$(git ls-remote origin refs/heads/feature/rest-dispatch | cut -c1-12)" >> "$LOG"
git fetch origin main >> "$LOG" 2>&1
echo "FETCH_RC=$?" >> "$LOG"
echo "BEHIND_ORIGIN_MAIN=$(git rev-list --count HEAD..origin/main)" >> "$LOG"
echo "AHEAD_OF_ORIGIN_FEATURE=$(git rev-list --count origin/feature/rest-dispatch..HEAD)" >> "$LOG"
echo "02475407_ancestor_of_main=$(git merge-base --is-ancestor 02475407 origin/main && echo yes || echo no)" >> "$LOG"
echo "b904fb0c_ancestor_of_main=$(git merge-base --is-ancestor b904fb0c origin/main && echo yes || echo no)" >> "$LOG"
echo "HEAD_BLOB=$(git rev-parse HEAD:rust/tools/api-surface-diff.py | cut -c1-12)" >> "$LOG"
echo "MAIN_BLOB=$(git rev-parse origin/main:rust/tools/api-surface-diff.py | cut -c1-12)" >> "$LOG"
echo "=== tracked files differing between HEAD and origin/main" >> "$LOG"
git diff --name-only HEAD origin/main >> "$LOG" 2>&1
echo "=== merge-tree dry run (no worktree write)" >> "$LOG"
git merge-tree --write-tree --name-only HEAD origin/main > /tmp/rd/merge-tree.out 2>&1
echo "MERGE_TREE_RC=$?" >> "$LOG"
head -8 /tmp/rd/merge-tree.out >> "$LOG"
echo "=== working tree state" >> "$LOG"
git status --porcelain >> "$LOG" 2>&1
echo "=== which offline selftest owns each new pin" >> "$LOG"
python3 - <<'PY' >> "$LOG" 2>&1
import re
path = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py"
lines = open(path).read().split("\n")
defs = []
for i, ln in enumerate(lines):
    m = re.match(r"^def (\w+)\(", ln)
    if m:
        defs.append((i + 1, m.group(1)))
def owner(lineno):
    cur = "<module>"
    for start, name in defs:
        if start <= lineno:
            cur = name
        else:
            break
    return cur
needles = [
    ("controller-bases-are-harvested-from-the-tree", "253-generalization"),
    ("no-handler-less-controller-base-is-harvested", "253-generalization"),
    ("every-harvested-base-registers-the-base-itself", "253-generalization"),
    ("handler-less-bases-exist-to-be-excluded", "253-census-control"),
    ("_EMPTY_ARG_VERB_DEC_RE =", "253-regex-constant"),
    ("leg_start = re.search", "287-integration-pin"),
    ("dispatch_clear_outcome(clears, dispatch_control", "287-integration-pin"),
    ("render_ledger raised %s", "render-arity-pin"),
    ("seeded_artifacts = sorted(", "render-arity-pin"),
    ('"Variable coercion: %s" % (', "arity-fix-at-the-bug-site"),
]
for needle, label in needles:
    hits = [i + 1 for i, ln in enumerate(lines) if needle in ln]
    if not hits:
        print("%-24s NOT_FOUND" % label)
    for h in hits:
        print("%-24s line %5d in %s()" % (label, h, owner(h)))
PY
cat "$LOG"
