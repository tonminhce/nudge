import json, re, subprocess, os

OPS = {
 "/auth/check-user": ["checkUserExists"],
 "/auth/sign-up": ["signUp"],
 "/auth/login-token": ["getLoginTokenFromCredentials"],
 "/auth/tokens": ["getAuthTokensFromLoginToken"],
 "/auth/token": ["renewToken"],
 "/auth/sign-out": ["signOut"],
 "/auth/me": ["currentUser"],
 "/auth/roles": [],
 "/auth/api-keys": ["createApiKey"],
 "/auth/api-keys/token": ["generateApiKeyToken"],
 "/auth/api-keys/revoke": ["revokeApiKey"],
 "/auth/verify-email": ["verifyEmailAndGetLoginToken"],
 "/auth/resend-email-verification-token": ["resendEmailVerificationToken"],
 "/auth/email-password-reset-link": ["emailPasswordResetLink"],
 "/auth/validate-password-reset-token": ["validatePasswordResetToken"],
 "/auth/update-password-via-reset-token": ["updatePasswordViaResetToken"],
 "/auth/workspace-invitations": ["sendInvitations", "findWorkspaceInvitations"],
 "/auth/workspace-invitations/resend": ["resendWorkspaceInvitation"],
 "/auth/workspace-invitations/delete": ["deleteWorkspaceInvitation"],
 "/auth/workspace-invitations/accept": ["signUpInWorkspace"],
 "/auth/workspace-invite-hash-valid": ["checkWorkspaceInviteHashIsValid"],
 "/auth/workspace-from-invite-hash": ["findWorkspaceFromInviteHash"],
 "/auth/otp/provision": ["initiateOTPProvisioning"],
 "/auth/otp/provision-user": ["initiateOTPProvisioningForAuthenticatedUser"],
 "/auth/otp/verify": ["verifyTwoFactorAuthenticationMethodForAuthenticatedUser"],
 "/auth/otp/tokens": ["getAuthTokensFromOTP"],
 "/auth/otp/recovery/tokens": ["getAuthTokensFromTwoFactorAuthenticationRecoveryCode"],
 "/auth/otp/backup-codes": ["generateTwoFactorAuthenticationBackupCodes"],
 "/auth/otp/backup-codes/status": ["twoFactorAuthenticationBackupCodeStatus"],
 "/auth/otp/method/delete": ["deleteTwoFactorAuthenticationMethod"],
 "/auth/otp/recovery/generate": ["generateTwoFactorAuthenticationRecoveryCode"],
 "/auth/workspace": [],
 "/auth/workspace/activate": ["activateWorkspace"],
 "/auth/impersonate": ["impersonate"],
 "/auth/impersonation/tokens": ["getAuthTokensFromLoginToken"],
 "/auth/stop-impersonation": ["stopImpersonation"],
 "/auth/sso/exchange-token": ["getAuthTokensFromSSOExchangeToken"],
}

src = {}
for root in ("rust/crates/server/src/metadata/api", "rust/crates/server/src/query"):
    for dp, _, fns in os.walk(root):
        for fn in fns:
            if fn.endswith(".rs"):
                p = os.path.join(dp, fn)
                src[p] = open(p, encoding="utf-8", errors="ignore").read()

ref = json.load(open("/tmp/auth-ref-roots.json"))
ref_fields = ref["metadata"]["ops"]

print("%-45s %-30s %-8s %s" % ("path", "root op", "refRoot", "portRegistry"))
for path, ops in OPS.items():
    if not ops:
        print("%-45s %-30s %-8s %s" % (path, "(none)", "NO", "-"))
        continue
    for op in ops:
        in_ref = op in ref_fields
        files = [p.split("/")[-1] for p, t in src.items()
                 if re.search(r'(name: "%s"|"%s",\s*OperationKind|("%s",\s*"))' % (op, op, op), t)]
        print("%-45s %-30s %-8s %s" % (path, op, "yes" if in_ref else "NO",
                                        ",".join(sorted(set(files))) or "MISSING"))
