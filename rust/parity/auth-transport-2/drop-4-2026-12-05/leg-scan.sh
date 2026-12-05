#!/bin/sh
# Every dropped route must have no live REST leg left in rust/tools.
# A hit is acceptable only inside a comment, a pin message, or a metadata carrier name.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$WT" || exit 1
for f in rust/tools/*.sh rust/tools/e2e/*.inc.sh rust/tools/*.py; do
  [ -f "$f" ] || continue
  hits=$(grep -n -E '/auth/(api-keys|workspace-invitations/delete|otp/(backup-codes/status|method/delete|provision-user)|me|roles|check-user|login-token)' "$f" 2>/dev/null | grep -v -E '^[0-9]+: *#')
  [ -n "$hits" ] || continue
  echo "== $f"
  printf '%s\n' "$hits" | sed 's|^|   |'
done
echo
echo "== any leg that posts to a /auth path on the port (should be none for dropped paths)"
grep -rn --include='*.sh' -E 'curl[^|]*127\.0\.0\.1:\$\{?[A-Z_]*\}?[0-9]*/auth/' rust/tools 2>/dev/null | head -40
