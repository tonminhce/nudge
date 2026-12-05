#!/bin/sh
# Reproduce the arm/stub column of ROW-CLASS-2026-12-05.md.
#
# Line-anchored on purpose. A cross-line regex makes a STUB_ROOTS list entry look like a dispatch arm
# (`    "getAuthTokensFromSSOExchangeToken",` followed somewhere later by an unrelated `=>`), and a
# single-file census misses `metadata/api/roles.rs:16`, which is where getRoles is actually armed. Both
# mistakes produced wrong numbers before this script existed.
set -u
DIR=rust/crates/server/src/metadata
REFS="${REFS:-HEAD origin/main}"
NAMES="signUp signUpInWorkspace getLoginTokenFromCredentials getAuthTokensFromLoginToken getAuthTokensFromOTP getAuthTokensFromSSOExchangeToken getAuthTokensFromTwoFactorAuthenticationRecoveryCode renewToken verifyEmailAndGetLoginToken initiateOTPProvisioning initiateOTPProvisioningForAuthenticatedUser verifyTwoFactorAuthenticationMethodForAuthenticatedUser deleteTwoFactorAuthenticationMethod generateTwoFactorAuthenticationBackupCodes twoFactorAuthenticationBackupCodeStatus generateTwoFactorAuthenticationRecoveryCode revokeTwoFactorAuthenticationRecoveryCode sendInvitations resendWorkspaceInvitation deleteWorkspaceInvitation createApiKey generateApiKeyToken revokeApiKey findWorkspaceInvitations impersonate stopImpersonation activateWorkspace getRoles currentUser signOut"

for n in $NAMES; do
  line=$(printf '%-56s' "$n")
  for ref in $REFS; do
    arm=$(git grep -n "\"$n\"" "$ref" -- "$DIR" 2>/dev/null | grep '=>' | head -1 | cut -d: -f2-)
    if [ -z "$arm" ]; then
      cst=$(git grep -h -E "pub const [A-Z0-9_]+: &str = \"$n\"" "$ref" -- "$DIR" 2>/dev/null | sed -E 's/.*pub const ([A-Z0-9_]+):.*/\1/' | head -1)
      if [ -n "$cst" ]; then
        arm=$(git grep -n -E "(^|[[:space:]])$cst([[:space:]]+if[[:space:]][^=]+)?[[:space:]]*=>" "$ref" -- "$DIR" 2>/dev/null | head -1 | cut -d: -f2-)
      fi
    fi
    line="$line$(printf '%-46s' "${arm:-NO-ARM}")"
  done
  echo "$line"
done
