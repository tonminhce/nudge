"""Capture the reference error envelope for the six stub auth roots.

Every leg is refusal-by-construction: a malformed address, a dead token, a password the
reference's own validator rejects. None of them can write a row, and the invitation/user
census is printed around the run so a surprise mutation is visible in the tracked output.
"""

import json
import subprocess
import urllib.error
import urllib.parse
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
TOKEN_FILE = "/tmp/mc-auth-envelope-token.json"
BASE = "http://127.0.0.1:3001"
subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
minted = json.load(open(TOKEN_FILE))
token = minted["token"]
origin = "http://" + minted["origin"].split("://", 1)[1]


def census():
    body = {
        "query": "query { findWorkspaceInvitations { id } }",
    }
    req = urllib.request.Request(BASE + "/metadata", data=json.dumps(body).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", urllib.parse.urlparse(origin).netloc)
    req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.read().decode("utf-8", "replace")[:200]
    except Exception as exc:
        return "census-unavailable %s" % exc


def ask(label, document, mode="anon"):
    body = {"query": document}
    req = urllib.request.Request(BASE + "/metadata", data=json.dumps(body).encode(), method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", urllib.parse.urlparse(origin).netloc)
    if mode == "token":
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            raw = resp.read().decode("utf-8", "replace")
            status = resp.status
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        status = err.code
    except Exception as exc:
        print("%s TRANSPORT %r" % (label, exc))
        return
    parsed = json.loads(raw)
    errors = parsed.get("errors") or []
    print("LEG %s" % label)
    print("  http=%s hasData=%s data=%s" % (
        status,
        "data" in parsed,
        json.dumps(parsed.get("data"), sort_keys=True)[:160],
    ))
    for error in errors:
        ext = error.get("extensions") or {}
        print("  message=%r" % error.get("message"))
        print("  code=%r subCode=%r locations=%s" % (
            ext.get("code"),
            ext.get("subCode"),
            json.dumps(error.get("locations")),
        ))
        print("  userFriendlyMessage=%s" % json.dumps(ext.get("userFriendlyMessage"), sort_keys=True))
        print("  otherExtensionKeys=%s" % ",".join(sorted(k for k in ext if k not in
              ("code", "subCode", "userFriendlyMessage", "serviceName"))))


LEGS = [
    ("signUp-bad-email", 'mutation { signUp(email: "not-an-email", password: "Password123") { tokens { accessOrWorkspaceAgnosticToken { token } } } }'),
    ("signUp-short-password", 'mutation { signUp(email: "parity-probe@example.com", password: "123") { tokens { accessOrWorkspaceAgnosticToken { token } } } }'),
    ("emailPasswordResetLink-bad-email", 'mutation { emailPasswordResetLink(email: "not-an-email") { success } }'),
    ("emailPasswordResetLink-unknown", 'mutation { emailPasswordResetLink(email: "parity-probe@example.com") { success } }'),
    ("validatePasswordResetToken-dead", 'query { validatePasswordResetToken(passwordResetToken: "dead-parity-token") { id email hasPassword } }'),
    ("updatePasswordViaResetToken-dead", 'mutation { updatePasswordViaResetToken(passwordResetToken: "dead-parity-token", newPassword: "Password123") { success } }'),
    ("resendEmailVerificationToken-unknown", 'mutation { resendEmailVerificationToken(email: "parity-probe@example.com", origin: "%s") { success } }' % origin),
    ("verifyEmailAndGetLoginToken-dead", 'mutation { verifyEmailAndGetLoginToken(emailVerificationToken: "dead-parity-token", email: "parity-probe@example.com", origin: "%s") { loginToken { token expiresAt } } }' % origin),
]

print("census-before: %s" % census())
for label, document in LEGS:
    ask(label, document, "anon")
print("census-after: %s" % census())
