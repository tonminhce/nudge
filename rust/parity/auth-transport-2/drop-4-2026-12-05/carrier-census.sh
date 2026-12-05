#!/bin/sh
# Carrier census for the roots this batch needs: is the root DECLARED (service.rs), is it in
# STUB_ROOTS (falls through to stub_root), and does it have a real dispatch ARM (string or const form)?
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
H="$WT/rust/crates/server/src/metadata/api/handlers.rs"
S="$WT/rust/crates/server/src/metadata/api/service.rs"
STUB_FROM=$(grep -n 'const STUB_ROOTS' "$H" | cut -d: -f1)
STUB_TO=$(awk -v s="$STUB_FROM" 'NR>s && /^\];/ {print NR; exit}' "$H")
echo "STUB_ROOTS lines: $STUB_FROM-$STUB_TO"
for n in signOut createApiKey generateApiKeyToken revokeApiKey sendInvitations \
         findWorkspaceInvitations deleteWorkspaceInvitation resendWorkspaceInvitation \
         twoFactorAuthenticationBackupCodeStatus generateTwoFactorAuthenticationBackupCodes \
         deleteTwoFactorAuthenticationMethod getAuthTokensFromTwoFactorAuthenticationRecoveryCode \
         getAuthTokensFromOTP verifyTwoFactorAuthenticationMethodForAuthenticatedUser \
         initiateOTPProvisioningForAuthenticatedUser revokeTfaMethod regenerateBackupCodes \
         recoveryTokens twoFactorAuthToken verifyTfaMethod; do
  decl=$(grep -n "\"$n\"" "$S" | head -1 | cut -d: -f1)
  stub=$(awk -v a="$STUB_FROM" -v b="$STUB_TO" -v n="$n" 'NR>a && NR<b && index($0, "\"" n "\",") {print NR; exit}' "$H")
  arm_str=$(grep -nE "\"$n\"( if| =>)" "$H" | head -1 | cut -d: -f1)
  consts=$(grep -nE "^const [A-Z_0-9]+: &str = \"$n\";" "$H" | sed 's/const \([A-Z_0-9]*\).*/\1/' | head -1)
  arm_const=""
  if [ -n "$consts" ]; then
    arm_const=$(grep -nE "^\s*${consts} (if .* )?=>" "$H" | head -1 | cut -d: -f1)
  fi
  printf "%-52s decl=%-6s stub=%-6s arm_str=%-6s arm_const=%s\n" "$n" "${decl:-no}" "${stub:-no}" "${arm_str:-no}" "${arm_const:-no}"
done
