#!/bin/bash
# Fold a batch: merge lane tips into main, splice the UI-tier ledger block, run the canonical gate,
# then publish (measure, splice the api-surface-diff block, commit the verdict + gate logs, push).
#
# Usage: bash /tmp/fold.sh <LETTER> <lane:tip> [<lane:tip> ...]
#
# Rules this script obeys, all of them learned in this session:
#  * it refuses to run when the working tree is dirty (an uncommitted fix would be lost by the merge);
#  * it NEVER edits a script while a script is running — this file is written once and then executed;
#  * the UI-tier block is replaced as a WHOLE span between the `GENERATED ui-parity-diff` markers, and the
#    lane's file is wrapped in that marker pair when it carries none;
#  * a dated baseline capture dir is never spliced (it was measured on a different surface);
#  * the publish refuses to commit unless the gate wrote GATE_DONE and the instrument stamped
#    BUILD_RC=0, BIN_FRESH=1, SEED_RC=0, MEASURE_RC=0.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge
LETTER=${1:-}
shift || true
cd "$REPO" || exit 1
[ -n "$LETTER" ] || { echo "usage: fold.sh <LETTER> <lane:tip>..."; exit 2; }

BASE=$(git rev-parse origin/main)
echo "BASE origin/main=$BASE  letter=$LETTER"

if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
  echo "ABORT: the working tree is dirty; commit or stash the change first"
  git status --porcelain --untracked-files=no | head -5
  exit 1
fi

for spec in "$@"; do
  lane=${spec%%:*}
  tip=${spec##*:}
  echo "=== verify lane=$lane tip=$tip"
  git cat-file -e "$tip^{commit}" 2>/dev/null || { echo "MISSING_COMMIT $tip"; exit 1; }
  T=$(git merge-tree --write-tree "$BASE" "$tip" 2>&1)
  if [ $? -ne 0 ]; then
    echo "MERGE_TREE_CONFLICT lane=$lane"
    echo "$T" | head -12 | cut -c1-160
    exit 1
  fi
  echo "  merge-tree OK; .rs files touched:"
  git diff --name-only "$BASE" "$tip" | grep '\.rs$' | sed 's/^/    /'
done

for spec in "$@"; do
  lane=${spec%%:*}
  tip=${spec##*:}
  echo "=== merge lane=$lane tip=$tip"
  git merge --no-ff "$tip" -m "Fold $lane into main for batch $LETTER" || { echo "MERGE_FAILED $lane"; exit 1; }
done

echo "=== splice the UI-tier ledger block"
UI_BLOCK=.worktrees/front-ui/rust/parity/frontui/ui-parity-diff.md
UI_DIRTY=$(git -C .worktrees/front-ui status --porcelain -- rust/parity/frontui/ui-parity-diff.md 2>/dev/null | wc -l)
if [ "$UI_DIRTY" -gt 0 ]; then
  echo "  the front-ui deliverable has $UI_DIRTY uncommitted path(s) - the published UI block stays as it is"
  UI_BLOCK=
fi
if [ -r "$UI_BLOCK" ]; then
  python3 - "$UI_BLOCK" <<'PY'
import re
import sys
block = open(sys.argv[1], encoding="utf-8").read().strip()
BEGIN = "<!-- BEGIN GENERATED ui-parity-diff -->"
END = "<!-- END GENERATED ui-parity-diff -->"
if BEGIN in block or END in block:
    block = block.replace(BEGIN, "").replace(END, "").strip()
block = BEGIN + "\n" + block + "\n" + END
path = "rust/UI_PARITY.md"
text = open(path, encoding="utf-8").read()
# Whole-line anchors, and the END must follow the BEGIN. `rust/UI_PARITY.md` quotes these markers in prose (the
# api-surface-diff section names its own END marker at line 15668), so an unanchored `text.index` can land on a
# sentence instead of the block: measure-batch-ledger.sh's region writer did exactly that and replaced 442 lines
# of ledger history with 39 row lines while reporting a successful write.
b = re.search("^%s$" % re.escape(BEGIN), text, re.M)
e = re.search("^%s$" % re.escape(END), text[b.start():], re.M) if b else None
if b and e:
    i = b.start()
    j = b.start() + e.end()
    head = text[:i].rstrip("\n")
    tail = text[j:].lstrip("\n")
    open(path, "w", encoding="utf-8").write(head + "\n" + block + "\n" + tail)
    print("  spliced the lane's UI block into the marker span")
else:
    anchor = "<!-- END GENERATED api-surface-diff -->"
    k = text.index(anchor) + len(anchor)
    open(path, "w", encoding="utf-8").write(text[:k] + "\n\n" + block + "\n" + text[k:])
    print("  marker pair added after the api-surface-diff block")
PY
else
  echo "  no UI block at $UI_BLOCK — the published block stays as it is"
fi

echo "=== splice the census-rows, front-ui-rows and dto-field-rows blocks"
# Splice from the MERGED TREE, not the lane worktree. Two measured reasons: (1) the gate just read the merged
# tree, so a block copied from a worktree can describe a different surface than the verdict published with it -
# witness BM13, where the four family regions never reached the ledger because the worktree copy was the older
# file; (2) AGENTS.md removes a lane's worktree in the same batch that folds it, so on any later batch the
# worktree path is simply unreadable and the loop's `no $src` line leaves the published block stale forever.
# The worktree copy stays as the fallback for the case where the lane owns a file that is not yet merged.
for spec in "coverage-census-rows:rust/parity/coverage-census-2026-12-05/ledger-rows.md:.worktrees/coverage-census/rust/parity/coverage-census-2026-12-05/ledger-rows.md" \
            "front-ui-rows:rust/parity/frontui/2026-12-05-ledger-rows.md:.worktrees/front-ui/rust/parity/frontui/2026-12-05-ledger-rows.md" \
            "dto-field-rows:rust/parity/dto-field-parity/ledger-rows.md:.worktrees/dto-field-parity/rust/parity/dto-field-parity/ledger-rows.md"; do
  kind=${spec%%:*}
  rest=${spec#*:}
  src=${rest%%:*}
  fallback=${rest#*:}
  [ -r "$src" ] || src=$fallback
  [ -r "$src" ] || { echo "  no $src - the $kind block stays as it is"; continue; }
  echo "  splice source: $src"
  python3 - "$kind" "$src" <<'PYEOF'
import re
import sys
kind, src = sys.argv[1], sys.argv[2]
BEGIN = "<!-- BEGIN GENERATED %s -->" % kind
END = "<!-- END GENERATED %s -->" % kind
block = open(src, encoding="utf-8").read().strip()
block = block.replace(BEGIN, "").replace(END, "").strip()
block = BEGIN + "\n" + block + "\n" + END
path = "rust/UI_PARITY.md"
text = open(path, encoding="utf-8").read()
b = re.search("^%s$" % re.escape(BEGIN), text, re.M)
e = re.search("^%s$" % re.escape(END), text[b.start():], re.M) if b else None
if b and e:
    i = b.start(); j = b.start() + e.end()
    head = text[:i].rstrip("\n"); tail = text[j:].lstrip("\n")
    out = head + "\n" + block + "\n" + tail
else:
    out = text.rstrip("\n") + "\n\n" + block
open(path, "w", encoding="utf-8").write(out)
print("  spliced the %s block" % kind)
PYEOF
done

echo "=== gate batch $LETTER"
bash "rust/tools/gate-batch.sh" "$LETTER"

echo "=== publish batch $LETTER"
LOG=/tmp/measure-ledger-$(echo "$LETTER" | tr 'A-Z' 'a-z').log \
RUN_LABEL=2026-12-05-$(git rev-parse --short HEAD)-seeded \
EVID=rust/parity/batch-$(echo "$LETTER" | tr 'A-Z' 'a-z') \
  sh /tmp/publish.sh "$LETTER"
echo "FOLD_$LETTER DONE"
