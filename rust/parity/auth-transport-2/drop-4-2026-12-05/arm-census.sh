#!/bin/sh
# Re-census the metadata-plane arms at origin/main without touching the worktree.
# A root is ARMED only when the dispatcher actually references it in a match arm,
# not when the name merely appears in a constant or a comment.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
REV="${1:-origin/main}"
HAND=rust/crates/server/src/metadata/api/handlers.rs
OUT=/tmp/arm-census-$(printf '%s' "$REV" | tr '/' '-').txt
git -C "$WT" show "$REV:$HAND" > /tmp/hand-$(printf '%s' "$REV" | tr '/' '-').rs 2>/dev/null || { echo "NO_HANDLERS_AT $REV"; exit 1; }
HANDFILE=/tmp/hand-$(printf '%s' "$REV" | tr '/' '-').rs
: > "$OUT"
{
  echo "rev=$REV handlers_bytes=$(wc -c < "$HANDFILE" | tr -d ' ')"
  for root in findWorkspaceInvitations signUpInWorkspace initiateOTPProvisioning \
    verifyTwoFactorAuthenticationMethodForAuthenticatedUser getAuthTokensFromOTP \
    getAuthTokensFromTwoFactorAuthenticationRecoveryCode generateTwoFactorAuthenticationBackupCodes \
    generateTwoFactorAuthenticationRecoveryCode getAuthTokensFromSSOExchangeToken \
    activateWorkspace impersonate stopImpersonation \
    createApiKey getAuthTokensFromLoginToken signOut renewToken signUp currentUser; do
    arm=$(grep -c "\"$root\" if " "$HANDFILE")
    any=$(grep -c "$root" "$HANDFILE")
    if [ "$arm" -ne 0 ]; then state=ARMED; elif [ "$any" -ne 0 ]; then state=NAME_ONLY; else state=ABSENT; fi
    printf '%-58s %-10s arm=%s name=%s\n' "$root" "$state" "$arm" "$any"
  done
  echo "--- cookie writer under metadata/ at $REV"
  git -C "$WT" grep -l -E 'set_cookie|SET_COOKIE' "$REV" -- rust/crates/server/src/metadata 2>/dev/null | sed 's/^/  /'
  echo "  files=$(git -C "$WT" grep -l -E 'set_cookie|SET_COOKIE' "$REV" -- rust/crates/server/src/metadata 2>/dev/null | wc -l | tr -d ' ')"
  echo "--- new commits since my merge base"
  git -C "$WT" log --oneline "c5635c3e..$REV" | sed 's/^/  /'
  echo "--- files changed"
  git -C "$WT" diff --stat "c5635c3e..$REV" | tail -30 | sed 's/^/  /'
} >> "$OUT" 2>&1
cat "$OUT"
