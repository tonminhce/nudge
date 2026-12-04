import json, os, re, collections

REPO = os.getcwd()
REG_FILES = ["routes.rs", "account_tokens.rs", "two_factor.rs",
             "workspace_lifecycle.rs", "sso.rs"]
REG_DIR = "rust/crates/server/src/auth"

# path -> registered methods, harvested from the router() bodies
registered = collections.defaultdict(set)
lines = {}
for f in REG_FILES:
    p = os.path.join(REG_DIR, f)
    for i, line in enumerate(open(p, encoding="utf-8").read().splitlines(), 1):
        m = re.search(r'\.route\(\s*\n?\s*"(/auth/[^"]+)"', line)
        if m:
            registered[m.group(1)].update(re.findall(r"\b(get|post|put|delete|patch)\(", line))
            lines.setdefault(m.group(1), "%s:%d" % (p, i))
        m2 = re.search(r'"(/auth/[^"]+)",\s*\n\s*(get|post|put|delete|patch)\(', line)
        if m2:
            registered[m2.group(1)].add(m2.group(2))
            lines.setdefault(m2.group(1), "%s:%d" % (p, i))

LEDGER = json.load(open("rust/parity/backend/"
                        "api-surface-diff-2026-12-04-e7ec2eb7-seeded.json"))
rows = {r["case"].split(":", 1)[1]: r for r in LEDGER["rows"] if r["kind"] == "route-extra"}

FRONT = {
    "/auth/check-user": "rust/crates/front-app/src/auth.rs:360",
    "/auth/sign-up": "rust/crates/front-app/src/auth.rs:372",
    "/auth/email-password-reset-link": "rust/crates/front-app/src/auth.rs:400",
    "/auth/verify-email": "rust/crates/front-app/src/pages/onboarding.rs:75 + pin :1151",
    "/auth/resend-email-verification-token": "rust/crates/front-app/src/pages/onboarding.rs:76 + pin :1154",
    "/auth/validate-password-reset-token": "rust/crates/front-app/src/pages/onboarding.rs:77 + pin :1158",
    "/auth/update-password-via-reset-token": "rust/crates/front-app/src/pages/onboarding.rs:78 + pin :1162",
    "/auth/workspace-from-invite-hash": "rust/crates/front-app/src/pages/onboarding.rs:79 + pin :1166",
}

CI_E2E = ("rust/tools/auth-e2e.sh", "rust/tools/e2e/")
MEASURE = ("rust/tools/seed-parity-fixture.py", "rust/tools/mint-port-token.py",
           "rust/tools/differ-fidelity-run.sh", "rust/tools/measure-batch-ledger.sh")
INSTRUMENT = ("rust/tools/api-surface-diff.py",)

scan_ext = (".rs", ".py", ".sh", ".mjs", ".js", ".ts")
skip = {"target", "dist", "node_modules", ".git", ".worktrees", "parity"}
callers = collections.defaultdict(list)
for dp, dns, fns in os.walk("rust"):
    dns[:] = [d for d in dns if d not in skip]
    for fn in fns:
        if not fn.endswith(scan_ext):
            continue
        p = os.path.join(dp, fn)
        if p.startswith(REG_DIR) and fn in REG_FILES:
            continue
        txt = open(p, encoding="utf-8", errors="ignore").read()
        for i, line in enumerate(txt.splitlines(), 1):
            if re.search(r'["/](/auth/%s)\b' % re.escape(""), line):
                pass
            for path in rows:
                if re.search(r'["\'= ]%s\b' % re.escape(path), line):
                    callers[path].append("%s:%d" % (p, i))

roots = json.load(open("/tmp/auth-ref-roots.json"))["metadata"]["ops"]
port_live = {e["path"] + "|" + e["op"]: e["verdict"]
             for e in json.load(open("/tmp/auth-port-graphql-probe.json"))}
ref_probe = json.load(open("/tmp/auth-ref-probe.json"))
OPS = json.load(open("/dev/stdin")) if False else None

OP_MAP = {
    "/auth/check-user": ["checkUserExists"], "/auth/sign-up": ["signUp"],
    "/auth/login-token": ["getLoginTokenFromCredentials"],
    "/auth/tokens": ["getAuthTokensFromLoginToken"], "/auth/token": ["renewToken"],
    "/auth/sign-out": ["signOut"], "/auth/me": ["currentUser"], "/auth/roles": [],
    "/auth/api-keys": ["createApiKey"], "/auth/api-keys/token": ["generateApiKeyToken"],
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
    "/auth/workspace": [], "/auth/workspace/activate": ["activateWorkspace"],
    "/auth/impersonate": ["impersonate"],
    "/auth/impersonation/tokens": ["getAuthTokensFromLoginToken"],
    "/auth/stop-impersonation": ["stopImpersonation"],
    "/auth/sso/exchange-token": ["getAuthTokensFromSSOExchangeToken"],
}

FAMILY = {
    "routes": "credential-core", "account_tokens": "account-tokens",
    "two_factor": "otp", "workspace_lifecycle": "workspace-lifecycle",
    "sso": "sso",
}

CLS = json.load(open("/tmp/auth-root-class.json"))
STUB_ROOTS, DISPATCH_ARMS = set(CLS["stub_roots"]), set(CLS["dispatch_arms"])
BLOCKING_TOOLS = INSTRUMENT + MEASURE

out = []
out.append("# Auth REST transport census (lane feature/auth-transport-2, 2026-12-04)\n")
out.append("Base tip measured by the coordinator: `485c92c0`, ledger "
           "`api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`, "
           "69 rows / 53 groups, of which 37 are `route-extra`.\n")
out.append("Reference probe: live `http://127.0.0.1:3001` (read-only), the method the port "
           "registers, body `{}` for unsafe methods (the differ's own rejected-by-construction "
           "shape). Port GraphQL probe: a server built from this worktree on `:3067`, "
           "authenticated `POST /metadata`.\n")
out.append("| # | REST path | methods | port registration | family | front caller | "
           "CI e2e caller | measure-pipeline caller | instrument caller | other tooling | "
           "reference REST | reference GraphQL root | port GraphQL root (live) | "
           "port GraphQL root (source verdict) | disposition |\n")
out.append("| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n")

n = 0
for path in sorted(rows, key=lambda x: (FAMILY.get(os.path.basename(rows[x]["portFileLine"].split(":")[0]).replace(".rs",""), "z"), x)):
    n += 1
    reg = rows[path]["portFileLine"]
    methods = ",".join(sorted(registered.get(path, set()))) or "post"
    ci = [c for c in callers[path] if c.startswith(CI_E2E)]
    meas = [c for c in callers[path] if c.startswith(MEASURE)]
    instr = [c for c in callers[path] if c.startswith(INSTRUMENT)]
    other = [c for c in callers[path] if c not in ci + meas + instr]
    front = FRONT.get(path, "-")
    ref_rest_bits = []
    for m, d in ref_probe.get(path, {}).items():
        ref_rest_bits.append("%s:%s%s" % (m, d["http"], " cannot-route" if d["cannotRoute"] else ""))
    ops = OP_MAP[path]
    root_txt = ", ".join(ops) if ops else "NONE"
    live = ", ".join(port_live.get(path + "|" + o, "?") for o in ops) if ops else "-"
    verdict = "; ".join(
        "%s: %s" % (o, "IMPLEMENTED" if o in DISPATCH_ARMS
                    else ("STUB-ONLY" if o in STUB_ROOTS else "ABSENT"))
        for o in ops) or "NO ROOT"
    blocked_by = sorted({c.split(":")[0].replace("rust/tools/", "")
                         for c in callers[path] if c.startswith(BLOCKING_TOOLS)})
    if not ops:
        disp = "REMOVE-NO-EQUIV"
    elif "STUB-ONLY" in verdict or "ABSENT" in verdict:
        disp = "BLOCKED-STUB"
    elif blocked_by:
        disp = "BLOCKED-DIFFER (%s)" % ", ".join(blocked_by)
    else:
        disp = "CLOSE-NOW"
    out.append("| %d | `%s` | %s | `%s` | %s | %s | %d %s | %d %s | %d | %d | %s | %s | %s | %s | %s |\n" % (
        n, path, methods, reg,
        FAMILY.get(os.path.basename(reg.split(":")[0]).replace(".rs", ""), "?"), front,
        len(ci), (ci[0].split(":")[0].replace("rust/tools/", "") if ci else ""),
        len(meas), (meas[0].split(":")[0].replace("rust/tools/", "") if meas else ""),
        len(instr), len(other), "; ".join(ref_rest_bits) or "-", root_txt, live, verdict, disp))

open("rust/parity/auth-transport-2026-12-04/census.md", "w").write("".join(out))
print("wrote census.md with", n, "rows")
for path in sorted(rows):
    print("%-42s callers=%d" % (path, len(callers[path])))
