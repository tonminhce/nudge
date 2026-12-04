import re
import subprocess
import json
import pathlib

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
RUST = WT + "/rust"

MAP = [
    ("/auth/otp/provision", "provision", "initiateOTPProvisioning"),
    ("/auth/otp/provision-user", "provision_for_user", "initiateOTPProvisioningForAuthenticatedUser"),
    ("/auth/otp/verify", "verify_method", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser"),
    ("/auth/otp/tokens", "otp_tokens", "getAuthTokensFromOTP"),
    ("/auth/otp/recovery/tokens", "recovery_tokens", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode"),
    ("/auth/otp/backup-codes", "backup_codes_generate", "generateTwoFactorAuthenticationBackupCodes"),
    ("/auth/otp/backup-codes/status", "backup_codes_status", "twoFactorAuthenticationBackupCodeStatus"),
    ("/auth/otp/method/delete", "method_delete", "deleteTwoFactorAuthenticationMethod"),
    ("/auth/otp/recovery/generate", "recovery_generate", "generateTwoFactorAuthenticationRecoveryCode"),
]

handlers = open(RUST + "/crates/server/src/metadata/api/handlers.rs").read()

consts = dict(re.findall(r"pub const (\w+): &str = \"([^\"]+)\"", handlers))

arm_block = handlers[handlers.index("pub async fn dispatch_public("):]
arm_block = arm_block[: arm_block.index("pub async fn", 10) if "pub async fn" in arm_block[10:] else len(arm_block)]
public_arms = set()
for m in re.finditer(r"^\s{8}([A-Z_][A-Z0-9_]*|\"([a-zA-Z][\w]*)\") =>", arm_block, re.M):
    name = m.group(2) or consts.get(m.group(1), m.group(1))
    public_arms.add(name)

auth_arms = set()
for m in re.finditer(r"\"([a-zA-Z][\w]*)\" if ctx\.is_(query|mutation)", handlers):
    auth_arms.add(m.group(1))
for m in re.finditer(r"^\s{8}([A-Z_][A-Z0-9_]*)(?: if [^=]+)? =>", handlers, re.M):
    if m.group(1) in consts:
        auth_arms.add(consts[m.group(1)])

service = open(RUST + "/crates/server/src/metadata/api/service.rs").read()
stub_names = set(re.findall(r"name: \"([a-zA-Z][\w]*)\",", service))

print("dispatch_public_arms=" + str(len(public_arms)) + " authenticated_arms=" + str(len(auth_arms)))
print("stub_root_names=" + str(len(stub_names)))

rows = []
for path, fn, root in MAP:
    in_arm = root in public_arms or root in auth_arms
    rows.append((path, fn, root, "ARM" if in_arm else "no-arm", "STUB" if root in stub_names else "not-in-table"))

for r in rows:
    print("OTP {:34s} fn={:22s} root={:58s} {:8s} {:16s}".format(*r))
print("OTP_WITH_REAL_CARRIER=" + str(sum(1 for r in rows if r[3] == "ARM")))

print("=== callers ===")
for path, fn, root, arm, stub in rows:
    prod = subprocess.run(
        ["grep", "-rn", path, "crates/front-app/src", "crates/front-core/src", "crates/front-ui/src"],
        cwd=RUST, capture_output=True, text=True).stdout.strip()
    tools = subprocess.run(["grep", "-rn", path, "tools"], cwd=RUST, capture_output=True, text=True).stdout.strip()
    tool_lines = [l for l in tools.splitlines() if l]
    ci = [l for l in tool_lines if "/e2e/" in l]
    print(f"{path}: product={len(prod.splitlines()) if prod else 0} tools={len(tool_lines)} e2e_inc={len(ci)}")
    if prod:
        print("   PRODUCT:", prod.replace(RUST + "/", "")[:220])
    for l in ci[:3]:
        print("   CI:", l[:160])

print("=== handler fn referenced outside its own file? ===")
for path, fn, root, arm, stub in rows:
    out = subprocess.run(["grep", "-rn", fn, "crates/server/src", "--include=*.rs"], cwd=RUST,
                         capture_output=True, text=True).stdout.strip().splitlines()
    other = [l for l in out if "/auth/two_factor.rs" not in l]
    print(f"{fn}: refs_outside_two_factor={len(other)}")
    for l in other[:2]:
        print("   ", l[:170])
