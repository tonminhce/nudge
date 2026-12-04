#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
LOG=/tmp/rd/step2-commit-push.log
: > "$LOG"
cd "$WT" || exit 9
echo "PRE_MERGE_HEAD=$(git rev-parse --short HEAD)" >> "$LOG"
echo "=== anchors on the dirty differ (post-edit line numbers)" >> "$LOG"
grep -n "^def port_specific_handler\|^def dispatch_clear_verdict\|^def dispatch_clear_control\|^def dispatch_clear_outcome\|^DISPATCH_CLEAR_CONTROL\|served, why = port_specific_handler\|if served or static_dispatch:\|dispatch_clear_outcome(clears\|record = {\|\"controlUsable\"\|missing-route:%s" rust/tools/api-surface-diff.py | cut -c1-95 >> "$LOG" 2>&1
echo "=== merge origin/main" >> "$LOG"
git merge --no-edit origin/main >> "$LOG" 2>&1
echo "MERGE_RC=$?" >> "$LOG"
echo "POST_MERGE_HEAD=$(git rev-parse --short HEAD)" >> "$LOG"
echo "DIRTY_AFTER_MERGE=$(git status --porcelain | tr '\n' ' ')" >> "$LOG"
if [ -f "$WT/.git/MERGE_HEAD" ]; then
  echo "MERGE_STILL_OPEN=1 CONFLICT_ABORT_REQUIRED=1" >> "$LOG"
  git diff --name-only --diff-filter=U >> "$LOG" 2>&1
  echo "STOPPED: conflicts, nothing committed" >> "$LOG"
  cat "$LOG"
  exit 7
fi
echo "DIFFER_STILL_DIRTY=$(git status --porcelain rust/tools/api-surface-diff.py | wc -l | tr -d ' ')" >> "$LOG"
echo "MERGED_DIFFER_BLOB=$(git rev-parse HEAD:rust/tools/api-surface-diff.py | cut -c1-12)" >> "$LOG"
git add rust/tools/api-surface-diff.py
echo "ADD_RC=$?" >> "$LOG"
echo "STAGED=$(git diff --cached --name-only | tr '\n' ' ')" >> "$LOG"
git commit -F - >> "$LOG" 2>&1 <<'MSG'
Pin the differ's route-clearing call site and stop harvesting handler-less controller bases

#287 (a route-missing row must not clear on any handler answer): the rule was
already correct at the function level -- port_specific_handler refuses transport
errors, bodyless answers, the SPA shell and cannot-route, and dispatch_clear_outcome
releases a path only when the path and the /rest/companies control both read
covered -- but the call site inside run_rest_surface had no pin, so two behaviour
mutants passed every selftest: one that released on any handler answer, one that
dropped the served guard. Five leg-body pins now hold the call site (single
dispatch_clear_verdict call, single dispatch_clear_outcome call, the covered-only
release with its continue, the gap-bucket record before the missing-route row, the
controlUsable field), and all five fire.

#253 (stop the differ from harvesting handler-less controller base paths): the
harvest is generalized from the single /file path to a census over every
@Controller base. A base enters the reference route set only when a verb decorator
registers the base itself (@Get() / @Get("")), which is what upstream actually
does, since reference routes come from base + verb-path pairs. Measured over the
2.61.0 tree: 42 controller bases, 23 register their own base and all 23 are
harvested, 0 handler-less bases appear in the route set, 19 are excluded (bare
/webhooks beside /webhooks/:id, /auth, /file, ...). The census has its own
denominator control so an empty harvest cannot read as agreement.

Also fixes a crash that was shipped before this commit: the Variable coercion
paragraph handed a single argument to two placeholders, so render_ledger raised
TypeError for every artifact and the ledger file was never written. Proven by
--determinism-check (rc 1 before the fix, 0 after) and pinned by four artifact
shapes in --differ-fidelity-selftest; re-applying the old format string makes all
four shapes fail with the named TypeError.

No emitted row text changed: the differ's rows, kinds and anchor strings are
byte-identical, so the tracked ledger prose needs no splice from this commit.
MSG
echo "COMMIT_RC=$?" >> "$LOG"
echo "NEW_HEAD=$(git rev-parse --short HEAD)" >> "$LOG"
echo "WORKTREE_CLEAN=$(git status --porcelain | wc -l | tr -d ' ')" >> "$LOG"
git push -u origin feature/rest-dispatch >> "$LOG" 2>&1
echo "PUSH_RC=$?" >> "$LOG"
echo "ORIGIN_FEATURE_AFTER=$(git ls-remote origin refs/heads/feature/rest-dispatch | cut -c1-12)" >> "$LOG"
echo "LOCAL_HEAD_AFTER=$(git rev-parse --short HEAD)" >> "$LOG"
cat "$LOG"
