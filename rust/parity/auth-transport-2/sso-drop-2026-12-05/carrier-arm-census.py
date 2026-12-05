import re

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
SRC = WT + "/rust/crates/server/src/metadata/api/handlers.rs"
lines = open(SRC, errors="replace").read().splitlines()

OPS = [
    ("POST /auth/sign-up", "signUp"),
    ("POST /auth/tokens", "getAuthTokensFromLoginToken"),
    ("POST /auth/token", "renewToken"),
    ("POST /auth/sign-out", "signOut"),
    ("POST /auth/sso/exchange-token", "getAuthTokensFromSSOExchangeToken"),
    ("POST /auth/otp/provision", "initiateOTPProvisioning"),
    ("POST /auth/otp/verify", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser"),
    ("POST /auth/otp/tokens", "getAuthTokensFromOTP"),
    ("POST /auth/otp/recovery/tokens", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode"),
    ("POST /auth/otp/backup-codes", "generateTwoFactorAuthenticationBackupCodes"),
    ("POST /auth/otp/recovery/generate", "generateTwoFactorAuthenticationRecoveryCode"),
    ("POST /auth/workspace", "signUpInNewWorkspace"),
    ("POST /auth/workspace/activate", "activateWorkspace"),
    ("POST /auth/impersonate", "impersonate"),
    ("POST /auth/impersonation/tokens", "getAuthTokensFromLoginToken"),
    ("POST /auth/stop-impersonation", "stopImpersonation"),
    ("GET|POST /auth/workspace-invitations", "sendInvitations"),
    ("POST /auth/workspace-invitations/accept", "signUpInWorkspace"),
]


def snake(op):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", op).upper()


def dispatch_region(opener):
    start = None
    for i, line in enumerate(lines):
        if re.search(r"(?:pub )?async fn %s\s*\(" % re.escape(opener), line):
            start = i
            break
    if start is None:
        return None, None
    depth = 0
    for i in range(start, len(lines)):
        depth += lines[i].count("{") - lines[i].count("}")
        if depth < 0:
            return start, i
    return start, len(lines) - 1


pub_s, pub_e = dispatch_region("dispatch_public")
auth_s, auth_e = dispatch_region("dispatch(")

for path, op in OPS:
    const = snake(op) + "_FIELD"
    arm = "none"
    decl = "none"
    for i, line in enumerate(lines, start=1):
        if ('"%s" =>' % op in line) or ("%s =>" % const in line) or ('"%s" if' % op in line):
            if pub_s is not None and pub_s + 1 <= i <= pub_e:
                arm = "dispatch_public:%d" % i
            elif auth_s is not None and auth_s + 1 <= i <= auth_e:
                arm = "dispatch:%d" % i if arm == "none" else arm
            else:
                arm = arm if arm != "none" else "other:%d" % i
        if re.match(r"\s*const %s\s*:" % const, line):
            decl = "handlers.rs:%d" % i
    print("%-36s %-52s arm=%-24s const=%s" % (path, op, arm, decl))
