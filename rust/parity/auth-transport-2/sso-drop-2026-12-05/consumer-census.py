#!/usr/bin/env python3
"""For each still-mounted /auth route in this block, count who depends on it.

A rest-route-extra row closes when the port stops serving a path the reference does not. The blocker
recorded in ROW.md is always "the carrier has no counterpart yet", but that is only the real blocker if
something in the port actually uses the route. This script splits the fifteen into:
  client  — the path appears in the shipped front-end sources (front-app/front-ui/front-core src)
  e2e     — the path appears in rust/tools/e2e/*.inc.sh or rust/tools/auth-e2e.sh
  rust    — the path appears in rust/crates outside its own defining file and outside #[cfg(test)] of it
  arm     — whether metadata/api/handlers.rs dispatches the carrier op the path maps to (census output)
Every count is a grep against the working tree, so the numbers can be re-derived from the paths printed.
"""
import glob
import os
import re
import subprocess

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
PATHS = [
    ("POST /auth/sign-up", "/auth/sign-up", "signUp"),
    ("POST /auth/tokens", "/auth/tokens", "getAuthTokensFromLoginToken"),
    ("POST /auth/token", "/auth/token", "renewToken"),
    ("POST /auth/sign-out", "/auth/sign-out", "signOut"),
    ("POST /auth/otp/provision", "/auth/otp/provision", "initiateOTPProvisioning"),
    ("POST /auth/otp/verify", "/auth/otp/verify", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser"),
    ("POST /auth/otp/backup-codes", "/auth/otp/backup-codes", "generateTwoFactorAuthenticationBackupCodes"),
    ("POST /auth/otp/recovery/generate", "/auth/otp/recovery/generate", "generateTwoFactorAuthenticationRecoveryCode"),
    ("POST /auth/workspace", "/auth/workspace", "signUpInNewWorkspace"),
    ("POST /auth/workspace/activate", "/auth/workspace/activate", "activateWorkspace"),
    ("POST /auth/impersonate", "/auth/impersonate", "impersonate"),
    ("POST /auth/impersonation/tokens", "/auth/impersonation/tokens", "getAuthTokensFromLoginToken"),
    ("POST /auth/stop-impersonation", "/auth/stop-impersonation", "stopImpersonation"),
    ("GET|POST /auth/workspace-invitations", "/auth/workspace-invitations", "sendInvitations"),
    ("POST /auth/workspace-invitations/accept", "/auth/workspace-invitations/accept", "signUpInWorkspace"),
]
CLIENT_DIRS = ["rust/crates/front-app/src", "rust/crates/front-ui/src", "rust/crates/front-core/src"]
HANDLERS = os.path.join(WT, "rust/crates/server/src/metadata/api/handlers.rs")
handlers_src = open(HANDLERS, errors="replace").read()


def rg_count(needle, roots, glob_expr=None):
    hits = []
    for root in roots:
        abs_root = os.path.join(WT, root)
        if not os.path.isdir(abs_root):
            continue
        cmd = ["grep", "-rn", "--include=" + (glob_expr or "*"), needle, abs_root]
        out = subprocess.run(cmd, capture_output=True, text=True)
        for line in out.stdout.splitlines():
            hits.append(line.replace(WT + "/", ""))
    return hits


def arm_present(op):
    const = re.sub(r"(?<!^)(?=[A-Z])", "_", op).upper() + "_FIELD"
    pat1 = '"%s" =>' % re.escape(op)
    pat2 = "%s =>" % const
    body = handlers_src
    pub = body.find("pub async fn dispatch_public")
    dispatch = body.find("pub async fn dispatch(")
    where = []
    for i, line in enumerate(body.splitlines(), start=1):
        if pat1 in line or pat2 in line:
            zone = "public" if pub != -1 and i > pub else "other"
            if dispatch != -1 and i > dispatch and i > pub:
                zone = "authenticated"
            where.append((i, zone))
    return where


print("%-40s %-6s %-5s %-5s %s" % ("route", "client", "e2e", "rust", "carrier arm (handlers.rs)"))
for label, path, op in PATHS:
    client = [h for d in CLIENT_DIRS for h in rg_count(path, [d])]
    e2e = [h for h in rg_count(path, ["rust/tools"], "*.sh")]
    rust = [h for h in rg_count('"%s"' % path, ["rust/crates"], "*.rs")]
    own = {h.split(":")[0] for h in rust if "/auth/" in h}
    rust_other = [h for h in rust if h.split(":")[0] not in own]
    arms = arm_present(op)
    print("%-40s %-6d %-5d %-5d %s" % (label, len(client), len(e2e), len(rust_other),
                                        "handlers.rs:" + ",".join(str(i) for i, _ in arms) if arms else "no arm"))
    if client:
        print("      client: " + " | ".join(h.split("/", 3)[-1][:70] for h in client[:4]))
    if e2e:
        print("      e2e:    " + " | ".join(h.split("rust/tools/", 1)[-1][:60] for h in e2e[:5]))
    if rust_other:
        print("      rust:   " + " | ".join(h.split("rust/crates/", 1)[-1][:70] for h in rust_other[:4]))
