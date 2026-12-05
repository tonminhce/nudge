#!/bin/sh
# Decide the eleven-path frame pin BEFORE the gate does. The pin asserts that each path has no
# .route( registration in the product region of the five auth routers; a path still registered
# would make the pin red, so this is the check that keeps an unpushed pin from becoming a red gate.
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport || exit 1
FILES="routes.rs account_tokens.rs two_factor.rs sso.rs workspace_lifecycle.rs api_keys.rs"
: > /tmp/eleven.txt
for f in $FILES; do
  git show "HEAD:rust/crates/server/src/auth/${f}" |
    awk '/^#\[cfg\(test\)\]/{exit} {print NR": "$0}' | sed "s|^|${f} |" >> /tmp/eleven.txt
done
bad=0
for p in /auth/api-keys /auth/api-keys/token /auth/api-keys/revoke /auth/workspace-invitations/delete \
  /auth/otp/backup-codes/status /auth/otp/method/delete /auth/otp/provision-user /auth/check-user \
  /auth/login-token /auth/me /auth/roles; do
  hit=$(grep -E "\.route\(\s*$|\"$p\"" /tmp/eleven.txt | grep -E "\"$p\"" | head -1)
  if [ -n "$hit" ]; then
    printf '  STILL REGISTERED  %-36s %s\n' "$p" "$hit"
    bad=$((bad + 1))
  else
    printf '  unregistered      %s\n' "$p"
  fi
done
echo "paths_still_registered=$bad (the pin is green when this is 0)"
