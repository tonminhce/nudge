import json
import subprocess
import sys
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
PDIR = WT + "/rust/parity/auth-roots-2026-12-04"
TOKEN_FILE = "/tmp/mc-ref-introspect-token.json"

ROOTS = [
    "renewToken",
    "signUp",
    "signUpInWorkspace",
    "getAuthTokensFromSSOExchangeToken",
    "getAuthTokensFromLoginToken",
    "getAuthTokensFromOTP",
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
    "verifyOtpAndGetAuthTokens",
    "createApiKey",
    "apiKey",
    "apiKeys",
    "revokeApiKey",
    "generateApiKeyToken",
    "currentWorkspace",
    "activateWorkspace",
    "impersonate",
    "stopImpersonation",
    "emailPasswordResetLink",
    "validatePasswordResetToken",
    "updatePasswordViaResetToken",
    "resendEmailVerificationToken",
    "verifyEmailAndGetLoginToken",
    "findWorkspaceInvitations",
]


def render(node):
    if not node:
        return "?"
    kind = node.get("kind")
    inner = node.get("ofType")
    if kind == "NON_NULL":
        return render(inner) + "!"
    if kind == "LIST":
        return "[" + render(inner) + "]"
    return node.get("name") or kind or "?"


def introspect(plane, document):
    url = "http://127.0.0.1:3001" + plane
    req = urllib.request.Request(url, data=json.dumps({"query": document}).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + data["token"])
    req.add_header("Host", origin)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return json.loads(resp.read().decode())
    except Exception as error:  # noqa: BLE001 - the capture prints the failure body
        return {"transportError": str(error)}


subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
data = json.load(open(TOKEN_FILE))
origin = data["origin"].split("://", 1)[1]

DOC = (
    "{ __type(name: \"%s\") { fields(includeDeprecated: true) { name args { name defaultValue "
    "type { kind name ofType { kind name ofType { kind name } } } } "
    "type { kind name ofType { kind name ofType { kind name } } } } } }"
)

lines = []
for plane in ("/graphql", "/metadata"):
    for parent in ("Query", "Mutation"):
        answer = introspect(plane, DOC % parent)
        fields = (((answer.get("data") or {}).get("__type") or {}) or {}).get("fields")
        if fields is None:
            lines.append("%s %s: no fields (%s)" % (plane, parent, json.dumps(answer)[:200]))
            continue
        by_name = {f["name"]: f for f in fields}
        for root in ROOTS:
            f = by_name.get(root)
            if not f:
                continue
            args = ", ".join(
                "%s: %s%s"
                % (
                    a["name"],
                    render(a["type"]),
                    "" if a.get("defaultValue") is None else " = " + str(a["defaultValue"]),
                )
                for a in (f.get("args") or [])
            )
            lines.append(
                "%s %s %s(%s) -> %s" % (plane, parent, root, args, render(f["type"]))
            )

open(PDIR + "/reference-root-contracts.txt", "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
