#!/usr/bin/env python3
"""WORK ORDER (a): every caller of the fifteen rest-route-extra paths, counted per path.

Globs used (the shell that runs this is irrelevant because the patterns are passed as argv, so no
unquoted --include can abort the sweep the way a zsh glob does):
    grep -rn --include='*.rs'  <path literal>  rust/crates/front-app/src rust/crates/front-ui/src
                                            rust/crates/front-core/src rust/crates/core/src
    grep -rn --include='*.sh' --include='*.py'  <path literal>  rust/tools
    grep -rn --include='*.rs'  <path literal>  rust/crates/server/src

Columns:
    client  shipped front-end sources (front-app + front-ui(=front design system) + front-core + core)
    tooling rust/tools harness scripts and instruments (battery legs live here)
    srv_own references inside the file that registers the route (handlers, mounts, its own pins)
    srv_oth references in any OTHER server file (cross-module pins, e.g. auth/routes.rs listing paths)

`parity` evidence files are deliberately excluded: they record what the path answered on a date and
must not be rewritten to match a later drop.
"""
import os
import subprocess

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
CLIENT = ["rust/crates/front-app/src", "rust/crates/front-ui/src", "rust/crates/front-core/src",
          "rust/crates/core/src"]
TOOLING = ["rust/tools"]
SERVER = "rust/crates/server/src"

# (path, methods, the file that registers it on the merged tree, the carrier op it maps to)
ROUTES = [
    ("/auth/sign-up", "POST", "auth/routes.rs", "signUp"),
    ("/auth/tokens", "POST", "auth/routes.rs", "getAuthTokensFromLoginToken"),
    ("/auth/token", "POST", "auth/routes.rs", "renewToken"),
    ("/auth/sign-out", "POST", "auth/routes.rs", "signOut"),
    ("/auth/otp/provision", "POST", "auth/two_factor.rs", "initiateOTPProvisioning"),
    ("/auth/otp/verify", "POST", "auth/two_factor.rs", "verifyTwoFactorAuthenticationMethodForAuthenticatedUser"),
    ("/auth/otp/backup-codes", "POST", "auth/two_factor.rs", "generateTwoFactorAuthenticationBackupCodes"),
    ("/auth/otp/recovery/generate", "POST", "auth/two_factor.rs", "generateTwoFactorAuthenticationRecoveryCode"),
    ("/auth/workspace-invitations", "GET|POST", "auth/account_tokens.rs", "sendInvitations"),
    ("/auth/workspace-invitations/accept", "POST", "auth/account_tokens.rs", "signUpInWorkspace"),
    ("/auth/workspace", "POST", "auth/workspace_lifecycle.rs", "signUpInNewWorkspace"),
    ("/auth/workspace/activate", "POST", "auth/workspace_lifecycle.rs", "activateWorkspace"),
    ("/auth/impersonate", "POST", "auth/workspace_lifecycle.rs", "impersonate"),
    ("/auth/impersonation/tokens", "POST", "auth/workspace_lifecycle.rs", "getAuthTokensFromLoginToken"),
    ("/auth/stop-impersonation", "POST", "auth/workspace_lifecycle.rs", "stopImpersonation"),
]

HANDLERS = os.path.join(WT, "rust/crates/server/src/metadata/api/handlers.rs")


def arm_line(op):
    """The dispatch line for an op in handlers.rs, or 'no arm'. Same test the carrier census uses:
    a literal "op" => match, or its SCREAMING_SNAKE const => match."""
    const = re.sub(r"(?<!^)(?=[A-Z])", "_", op).upper() + "_FIELD"
    for i, line in enumerate(open(HANDLERS, errors="replace"), start=1):
        if ('"%s" =>' % op) in line or ("%s =>" % const) in line:
            return "handlers.rs:%d" % i
    return "no arm"



def hits(needle, roots, includes):
    out = []
    for root in roots:
        abs_root = os.path.join(WT, root)
        if not os.path.isdir(abs_root):
            out.append(("MISSING_DIR", root))
            continue
        cmd = ["grep", "-rn"]
        for inc in includes:
            cmd += ["--include=" + inc]
        cmd += ["-F", needle, abs_root]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        for line in proc.stdout.splitlines():
            out.append(line.replace(WT + "/", ""))
    return out


def classify(rows, owner):
    own = [r for r in rows if ("/" + owner) in r or r.startswith(owner)]
    other = [r for r in rows if r not in own]
    return own, other


print("fifteen rest-route-extra paths, caller census on the merged tree (HEAD %s)"
      % subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"],
                       capture_output=True, text=True).stdout.strip())
print()
print("%-34s %-6s %-7s %-8s %-7s %s" % ("path", "client", "tooling", "srv_own", "srv_oth", "carrier arm"))
totals = {}
for path, methods, owner in ROUTES:
    client = hits('"%s"' % path, CLIENT, ["*.rs"]) + hits("'%s'" % path, CLIENT, ["*.rs"])
    tooling = hits(path, TOOLING, ["*.sh", "*.py"])
    srv = hits('"%s"' % path, [SERVER], ["*.rs"])
    own, other = classify(srv, owner)
    totals[path] = (len(client), len(tooling), len(own), len(other))
    print("%-34s %-6d %-7d %-8d %-7d" % (path, len(client), len(tooling), len(own), len(other)))

print()
print("per-path detail (first 3 tooling hits and every client hit):")
for path, methods, owner in ROUTES:
    client = hits('"%s"' % path, CLIENT, ["*.rs"])
    tooling = hits(path, TOOLING, ["*.sh", "*.py"])
    print("  %s" % path)
    for row in client:
        print("      client : %s" % row[-96:])
    battery = [t for t in tooling if "/e2e/" in t or t.endswith("auth-e2e.sh")]
    instruments = [t for t in tooling if t not in battery]
    print("      battery: %d legs  instruments: %d files-lines" % (len(battery), len(instruments)))
    for row in battery[:4]:
        print("         %s" % row[-92:])
