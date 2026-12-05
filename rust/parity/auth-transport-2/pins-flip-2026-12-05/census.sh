#!/bin/sh
# Slices ONLY the first `pub fn router()` body before #[cfg(test)]: an awk range
# re-arms on the test-module routers and over-counts (measured 4 vs 3 in account_tokens.rs).
SLICE='import sys
s = sys.stdin.read().split("#[cfg(test)]")[0]
i = s.find("pub fn router()")
print(s[i:i + s[i:].find("\n}") + 1].count(".route(") if i >= 0 else 0)'
# Caller + registration census for the three dropped paths, both sides from git objects vs the worktree.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$WT" || exit 1
EXTS="rust/crates rust/tools"
for path in '/auth/login-token' '/auth/roles' '/auth/workspace-invitations/resend'; do
  before=$(git grep -h -c "$path" HEAD -- $EXTS 2>/dev/null | awk '{s+=$1} END{print s+0}')
  after=$(grep -r "$path" $EXTS --include='*.rs' --include='*.sh' --include='*.py' --include='*.mjs' \
    --include='*.js' --include='*.ts' --include='*.html' 2>/dev/null | wc -l | tr -d ' ')
  printf '%-38s before=%s after=%s\n' "$path" "$before" "$after"
done
echo '=== after-side remaining lines (all three paths) ==='
grep -rn '/auth/login-token\|/auth/roles\|/auth/workspace-invitations/resend' $EXTS --include='*.rs' --include='*.sh' --include='*.py' 2>/dev/null | sed 's/^/  /'
echo '=== router registration totals ==='
tot_b=0; tot_a=0
for f in routes.rs account_tokens.rs two_factor.rs workspace_lifecycle.rs sso.rs; do
  b=$(git show "HEAD:rust/crates/server/src/auth/$f" | python3 -c "$SLICE")
  a=$(python3 -c "$SLICE" < "rust/crates/server/src/auth/$f")
  tot_b=$((tot_b + b)); tot_a=$((tot_a + a))
  printf '  %-24s before=%s after=%s\n' "$f" "$b" "$a"
done
printf 'TOTAL before=%s after=%s\n' "$tot_b" "$tot_a"
echo '=== ledger absolute anchors for the three rows ==='
grep -n 'reference cannot route /auth/login-token\|reference cannot route /auth/roles \|reference cannot route /auth/workspace-invitations/resend' rust/UI_PARITY.md
echo '=== rows_total / route_extra in the tracked block ==='
awk '/BEGIN GENERATED api-surface-diff/,/END GENERATED api-surface-diff/' rust/UI_PARITY.md | grep -c '^| rest | route-extra'
awk '/BEGIN GENERATED api-surface-diff/,/END GENERATED api-surface-diff/' rust/UI_PARITY.md | grep -c '^| '
