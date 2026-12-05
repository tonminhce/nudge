#!/bin/sh
# Which of this lane's commits actually reached origin/main? A fold of an earlier lane tip leaves
# later pins unmerged while the merge commit still says "Fold auth into main", so test each literal.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
REV="${1:-origin/main}"
for path in rust/crates/server/src/auth/routes.rs \
            rust/crates/server/src/auth/two_factor.rs \
            rust/crates/server/src/auth/account_tokens.rs \
            rust/crates/server/src/auth/workspace_lifecycle.rs \
            rust/tools/auth-e2e.sh rust/tools/e2e/two-factor.inc.sh \
            rust/tools/e2e/account-tokens.inc.sh rust/tools/e2e/workspace-lifecycle.inc.sh \
            rust/parity/auth-transport-2/drop-4-2026-12-05/ROW.md; do
  if git -C "$WT" cat-file -e "$REV:$path" 2>/dev/null; then
    git -C "$WT" show "$REV:$path" > /tmp/chk-current.rs
    echo "== $path ($(wc -l < /tmp/chk-current.rs | tr -d ' ') lines)"
  else
    echo "== $path  ABSENT_AT_REV"
    continue
  fi
  case "$path" in
    *routes.rs)
      for lit in '/auth/sign-up' '/auth/api-keys"' 'a_dropped_auth_path_answers_the_reference_cannot_route_frame' \
                 'the_current_user_flow_is_routed_on_the_metadata_plane_only' 'Cannot POST'; do
        printf '   %-70s %s\n' "$lit" "$(grep -c -- "$lit" /tmp/chk-current.rs)"
      done ;;
    *two_factor.rs)
      for lit in '/auth/otp/provision-user' 'async fn provision_for_user' \
                 'the_authenticated_provisioning_flow_is_routed_on_the_metadata_plane_only' \
                 '/auth/otp/backup-codes/status' '/auth/otp/method/delete'; do
        printf '   %-70s %s\n' "$lit" "$(grep -c -- "$lit" /tmp/chk-current.rs)"
      done ;;
    *auth-e2e.sh)
      for lit in 'md_provision_user' 'PROVISION_USER_QUERY' 'API_KEY_EXPIRED' 'check "minting for expired'; do
        printf '   %-70s %s\n' "$lit" "$(grep -c -- "$lit" /tmp/chk-current.rs)"
      done ;;
    *two-factor.inc.sh)
      for lit in 'md_provision_user' 'curl' 'provision-user'; do
        printf '   %-70s %s\n' "$lit" "$(grep -c -- "$lit" /tmp/chk-current.rs)"
      done ;;
    *)
      for lit in 'md_' 'api-keys' 'provision-user' 'backup-codes/status'; do
        printf '   %-70s %s\n' "$lit" "$(grep -c -- "$lit" /tmp/chk-current.rs)"
      done ;;
  esac
done
echo "--- dropped REST registrations still present at $REV (product region only)"
for f in routes account_tokens two_factor sso workspace_lifecycle; do
  p=rust/crates/server/src/auth/$f.rs
  git -C "$WT" show "$REV:$p" 2>/dev/null | awk '/#\[cfg\(test\)\]/{exit} /\.route\("\/auth/{print}' \
    | sed 's/^ *//' | sed "s|^|  $f: |"
done
echo "--- the seven paths the ledger should no longer charge the port for"
git -C "$WT" show "$REV:rust/UI_PARITY.md" 2>/dev/null > /tmp/uip-current.md
for path in api-keys api-keys/token api-keys/revoke workspace-invitations/delete otp/backup-codes/status otp/method/delete otp/provision-user; do
  printf '   %-34s ledger_rows=%s\n' "/auth/$path" "$(grep -c -- "/auth/$path" /tmp/uip-current.md)"
done
