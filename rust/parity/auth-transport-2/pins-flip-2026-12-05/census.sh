#!/bin/sh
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
  b=$(git show "HEAD:rust/crates/server/src/auth/$f" | awk '/pub fn router/,/^\}/' | grep -c '\.route(')
  a=$(awk '/pub fn router/,/^\}/' "rust/crates/server/src/auth/$f" | grep -c '\.route(')
  tot_b=$((tot_b + b)); tot_a=$((tot_a + a))
  printf '  %-24s before=%s after=%s\n' "$f" "$b" "$a"
done
printf 'TOTAL before=%s after=%s\n' "$tot_b" "$tot_a"
echo '=== ledger absolute anchors for the three rows ==='
grep -n 'reference cannot route /auth/login-token\|reference cannot route /auth/roles \|reference cannot route /auth/workspace-invitations/resend' rust/UI_PARITY.md
echo '=== rows_total / route_extra in the tracked block ==='
awk '/GENERATED api-surface-diff BEGIN/,/GENERATED api-surface-diff END/' rust/UI_PARITY.md | grep -c '^| rest | route-extra'
awk '/GENERATED api-surface-diff BEGIN/,/GENERATED api-surface-diff END/' rust/UI_PARITY.md | grep -c '^| '
