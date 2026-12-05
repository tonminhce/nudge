#!/bin/sh
# Registration census for the 19 open rest-route-extra rows, measured at four
# revisions: the sha the coordinator says batch-BF armed, my pushed tip, my local
# head, and origin/main. No carrier names are invented here: the arm state for the
# coordinator's family A/B roots comes from arm-census.sh.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$WT" || exit 1
FILES="routes.rs account_tokens.rs two_factor.rs sso.rs workspace_lifecycle.rs"
PATHS="/auth/impersonate /auth/impersonation/tokens /auth/otp/backup-codes /auth/otp/provision
/auth/otp/provision-user /auth/otp/recovery/generate /auth/otp/recovery/tokens /auth/otp/tokens
/auth/otp/verify /auth/sign-out /auth/sign-up /auth/sso/exchange-token /auth/stop-impersonation
/auth/token /auth/tokens /auth/workspace /auth/workspace-invitations
/auth/workspace-invitations/accept /auth/workspace/activate"

for REV in 5bb8eba7 origin/feature/auth-transport-2 HEAD origin/main; do
  echo "=== rev $REV -> $(git rev-parse --short "$REV" 2>/dev/null)"
  : > /tmp/bf-reg-lines.txt
  for f in $FILES; do
    git show "${REV}:rust/crates/server/src/auth/${f}" 2>/dev/null |
      grep -n '\.route(' | sed "s|^|${f}#|" >> /tmp/bf-reg-lines.txt
  done
  echo "  total .route( literals across the five auth routers: $(wc -l < /tmp/bf-reg-lines.txt | tr -d ' ')"
  for p in $PATHS; do
    hit=$(grep -- "#.*\"$p\"" /tmp/bf-reg-lines.txt | head -1 | tr -d ' ')
    if [ -n "$hit" ]; then
      f=${hit%%#*}; rest=${hit#*#}; ln=${rest%%:*}
      printf '  %-38s REGISTERED  %s:%s\n' "$p" "$f" "$ln"
    else
      printf '  %-38s DROPPED\n' "$p"
    fi
  done
done
