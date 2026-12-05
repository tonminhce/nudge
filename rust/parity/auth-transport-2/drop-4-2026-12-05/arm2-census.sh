#!/bin/sh
# Arm census that reads the dispatcher BOTH ways: the guarded string form ("root" if ... =>) and
# the const form (CONST_FIELD => ...), because port_op_status in the differ resolves a const alias
# before it looks for a fat arrow. A root counted NAME_ONLY by the string form alone can still be
# armed under its const name.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$WT" || exit 1
REV="${1:-origin/main}"
git show "${REV}:rust/crates/server/src/metadata/api/handlers.rs" > /tmp/arm2-hand.rs
git show "${REV}:rust/crates/server/src/metadata/api/service.rs" > /tmp/arm2-svc.rs 2>/dev/null || : > /tmp/arm2-svc.rs
python3 - "$REV" <<'PY'
import re, sys
rev = sys.argv[1]
src = open("/tmp/arm2-hand.rs").read()
svc = open("/tmp/arm2-svc.rs").read()
consts = dict(re.findall(r'const\s+(\w+)\s*:\s*&str\s*=\s*"([^"]+)"', src))
stubs = set(re.findall(r'StubRoot\s*\{\s*name:\s*"([^"]+)"', svc))
roots = ["getAuthTokensFromOTP", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
         "initiateOTPProvisioning", "initiateOTPProvisioningForAuthenticatedUser",
         "getAuthTokensFromSSOExchangeToken", "signUpInWorkspace", "signUp", "signOut",
         "renewToken", "getAuthTokensFromLoginToken", "generateTwoFactorAuthenticationRecoveryCode",
         "generateTwoFactorAuthenticationBackupCodes", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
         "impersonate", "stopImpersonation", "activateWorkspace", "findWorkspaceInvitations",
         "sendInvitations", "createWorkspace"]
print(f"rev={rev} consts_declared={len(consts)} stub_roots_in_service={len(stubs)}")
for r in roots:
    names = [r] + [c for c, v in consts.items() if v == r]
    direct = len(re.findall(rf'"{r}"\s+(if|=>)', src))
    via_const = 0
    site = ""
    for n in names[1:]:
        m = re.search(rf'\b{n}\b\s*(if[^\n]*?)?=>', src)
        if m:
            via_const += 1
            site = f"{n}@line{src[:m.start()].count(chr(10)) + 1}"
    kind = "STUB" if r in stubs else ""
    state = "ARMED" if (direct or via_const) else ("STUB" if kind else "NO_ARM")
    print(f"  {r:56s} direct={direct} const_arm={via_const} {site:34s} {state}")
PY
