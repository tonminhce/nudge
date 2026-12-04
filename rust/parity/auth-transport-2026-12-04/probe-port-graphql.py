import json, urllib.request, urllib.error, re

tok = json.load(open("/tmp/auth-lane-port-token.json"))
ORIGIN = "http://127.0.0.1:3067"
TOKEN = tok["token"]

DOCS = [
    ("/auth/check-user", "checkUserExists",
     'query{ checkUserExists(email: "rejected-by-construction") { exists availableWorkspacesCount isEmailVerified } }'),
    ("/auth/sign-up", "signUp",
     'mutation{ signUp(email: "not-an-email", password: "x") { __typename } }'),
    ("/auth/login-token", "getLoginTokenFromCredentials",
     'mutation{ getLoginTokenFromCredentials(email: "not-an-email", password: "x") { __typename } }'),
    ("/auth/tokens", "getAuthTokensFromLoginToken",
     'mutation{ getAuthTokensFromLoginToken(loginToken: "junk", origin: "http://x") { __typename } }'),
    ("/auth/token", "renewToken",
     'mutation{ renewToken(appToken: "junk") { __typename } }'),
    ("/auth/sign-out", "signOut",
     'mutation{ signOut(refreshToken: "junk") { __typename } }'),
    ("/auth/me", "currentUser", 'query{ currentUser { id } }'),
    ("/auth/api-keys", "createApiKey",
     'mutation{ createApiKey(input: {}) { __typename } }'),
    ("/auth/api-keys/token", "generateApiKeyToken",
     'mutation{ generateApiKeyToken(apiKeyId: "00000000-0000-0000-0000-000000000000") { __typename } }'),
    ("/auth/api-keys/revoke", "revokeApiKey",
     'mutation{ revokeApiKey(input: {}) { __typename } }'),
    ("/auth/verify-email", "verifyEmailAndGetLoginToken",
     'mutation{ verifyEmailAndGetLoginToken(emailVerificationToken: "junk", email: "a@b.test") { __typename } }'),
    ("/auth/resend-email-verification-token", "resendEmailVerificationToken",
     'mutation{ resendEmailVerificationToken(email: "nobody@nudge.test") { __typename } }'),
    ("/auth/email-password-reset-link", "emailPasswordResetLink",
     'mutation{ emailPasswordResetLink(email: "nobody@nudge.test") { __typename } }'),
    ("/auth/validate-password-reset-token", "validatePasswordResetToken",
     'query{ validatePasswordResetToken(passwordResetToken: "junk") { email hasPassword id } }'),
    ("/auth/update-password-via-reset-token", "updatePasswordViaResetToken",
     'mutation{ updatePasswordViaResetToken(passwordResetToken: "junk", newPassword: "Aa1!aaaaaaa") { __typename } }'),
    ("/auth/workspace-invitations", "sendInvitations",
     'mutation{ sendInvitations(emails: ["rejected-by-construction"]) { success result errors } }'),
    ("/auth/workspace-invitations", "findWorkspaceInvitations",
     'query{ findWorkspaceInvitations { __typename } }'),
    ("/auth/workspace-invitations/resend", "resendWorkspaceInvitation",
     'mutation{ resendWorkspaceInvitation(appTokenId: "00000000-0000-0000-0000-000000000000") { __typename } }'),
    ("/auth/workspace-invitations/delete", "deleteWorkspaceInvitation",
     'mutation{ deleteWorkspaceInvitation(appTokenId: "00000000-0000-0000-0000-000000000000") { __typename } }'),
    ("/auth/workspace-invitations/accept", "signUpInWorkspace",
     'mutation{ signUpInWorkspace(email: "not-an-email", password: "x", workspaceId: "junk") { __typename } }'),
    ("/auth/workspace-invite-hash-valid", "checkWorkspaceInviteHashIsValid",
     'query{ checkWorkspaceInviteHashIsValid(inviteHash: "nope") { isValid } }'),
    ("/auth/workspace-from-invite-hash", "findWorkspaceFromInviteHash",
     'query{ findWorkspaceFromInviteHash(inviteHash: "nope") { id } }'),
    ("/auth/otp/provision", "initiateOTPProvisioning",
     'mutation{ initiateOTPProvisioning(loginToken: "junk", origin: "http://x") { __typename } }'),
    ("/auth/otp/provision-user", "initiateOTPProvisioningForAuthenticatedUser",
     'mutation{ initiateOTPProvisioningForAuthenticatedUser { __typename } }'),
    ("/auth/otp/verify", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
     'mutation{ verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000") { __typename } }'),
    ("/auth/otp/tokens", "getAuthTokensFromOTP",
     'mutation{ getAuthTokensFromOTP(otp: "000000", loginToken: "junk", origin: "http://x") { __typename } }'),
    ("/auth/otp/recovery/tokens", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
     'mutation{ getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode: "junk", loginToken: "junk", origin: "http://x") { __typename } }'),
    ("/auth/otp/backup-codes", "generateTwoFactorAuthenticationBackupCodes",
     'mutation{ generateTwoFactorAuthenticationBackupCodes(otp: "000000") { __typename } }'),
    ("/auth/otp/backup-codes/status", "twoFactorAuthenticationBackupCodeStatus",
     'query{ twoFactorAuthenticationBackupCodeStatus { __typename } }'),
    ("/auth/otp/method/delete", "deleteTwoFactorAuthenticationMethod",
     'mutation{ deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: "junk") { __typename } }'),
    ("/auth/otp/recovery/generate", "generateTwoFactorAuthenticationRecoveryCode",
     'mutation{ generateTwoFactorAuthenticationRecoveryCode(userId: "junk", otp: "000000") { __typename } }'),
    ("/auth/workspace/activate", "activateWorkspace",
     'mutation{ activateWorkspace(data: {}) { __typename } }'),
    ("/auth/impersonate", "impersonate",
     'mutation{ impersonate(userId: "junk", workspaceId: "junk") { __typename } }'),
    ("/auth/stop-impersonation", "stopImpersonation",
     'mutation{ stopImpersonation { __typename } }'),
    ("/auth/sso/exchange-token", "getAuthTokensFromSSOExchangeToken",
     'mutation{ getAuthTokensFromSSOExchangeToken(ssoExchangeToken: "junk") { __typename } }'),
    ("/auth/roles", "__roles_probe__", 'query{ roles { __typename } }'),
    ("/auth/workspace", "__createWorkspace_probe__",
     'mutation{ createWorkspace(data: {}) { __typename } }'),
]

ABSENT = re.compile(r'cannot query field "[a-z]', re.I)
PRESENT_HINT = re.compile(r"must have a selection of subfields|must not have a selection|"
                          r"is required|was not provided|cannot find null for", re.I)

out = []
for path, op, doc in DOCS:
    req = urllib.request.Request(
        ORIGIN + "/metadata",
        data=json.dumps({"query": doc}).encode(),
        headers={"Content-Type": "application/json",
                 "authorization": "Bearer " + TOKEN}, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=45) as resp:
            st, raw = resp.status, resp.read()
    except urllib.error.HTTPError as err:
        st, raw = err.code, err.read()
    except Exception as exc:
        out.append((path, op, 0, "transport:%s" % str(exc)[:80], "ERR"))
        continue
    try:
        doc_ans = json.loads(raw)
    except Exception:
        out.append((path, op, st, "non-json", "ERR"))
        continue
    errs = doc_ans.get("errors") or []
    msg = (errs[0].get("message") if errs else "") or ""
    if not errs and doc_ans.get("data") is not None:
        verdict = "ANSWERED"
    elif ABSENT.search(msg):
        verdict = "ABSENT"
    elif PRESENT_HINT.search(msg):
        verdict = "PRESENT"
    else:
        verdict = "DISPATCHED"
    out.append((path, op, st, re.sub(r"\s+", " ", msg)[:110], verdict))

print("%-40s %-56s %-5s %-11s %s" % ("path", "root op", "http", "verdict", "first error"))
for path, op, st, msg, verdict in out:
    print("%-40s %-56s %-5s %-11s %s" % (path, op, st, verdict, msg))
json.dump([{"path": p, "op": o, "http": s, "verdict": v, "msg": m} for p, o, s, m, v in out],
          open("/tmp/auth-port-graphql-probe.json", "w"), indent=1)
