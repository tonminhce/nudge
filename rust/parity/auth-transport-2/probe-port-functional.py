import json, urllib.request, urllib.error, subprocess, sys

tok = json.load(open("/tmp/auth-lane-port-token.json"))["token"]
creds = json.load(open("/tmp/nudge-parity-creds.json"))
ORIGIN = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3067"
WS = "225e7928-607e-438c-b6c2-950a7b675206"
INVITE = "a9bc3907-146c-49a8-9815-0d394308934c"
EMAIL = creds["email"]


def gql(q, token=tok):
    req = urllib.request.Request(ORIGIN + "/metadata",
                                 data=json.dumps({"query": q}).encode(),
                                 headers={"Content-Type": "application/json",
                                          "authorization": "Bearer " + token},
                                 method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"_http": e.code, **json.loads(e.read()[:600] or b"{}")}
    except Exception as ex:
        return {"_err": str(ex)[:160]}


def psql(sql):
    env = dict(__import__("os").environ, PGPASSWORD="postgres")
    return subprocess.run(["psql", "-h", "127.0.0.1", "-p", "5444", "-U", "postgres",
                           "-d", "nudge_ui_parity", "-tAc", sql],
                          capture_output=True, text=True, env=env).stdout.strip()


CASES = [
    ("/auth/check-user", "checkUserExists",
     'query{ checkUserExists(email: "%s") { exists isEmailVerified availableWorkspacesCount } }' % EMAIL,
     "count:select count(*) from core.workspace"),
    ("/auth/sign-up", "signUp",
     'mutation{ signUp(email: "authlane-rt@parity.test", password: "SuperSecret123") '
     '{ availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }',
     "count:select count(*) from core.\"user\" where email='authlane-rt@parity.test'"),
    ("/auth/login-token", "getLoginTokenFromCredentials",
     'mutation{ getLoginTokenFromCredentials(email: "%s", password: "%s", origin: "%s") { loginToken } }'
     % (EMAIL, creds["password"], ORIGIN), "len:loginToken"),
    ("/auth/email-password-reset-link", "emailPasswordResetLink",
     'mutation{ emailPasswordResetLink(email: "%s") { __typename } }' % EMAIL,
     "count:select count(*) from core.\"appToken\" at join core.\"appAuthToken\" aat on aat.\"appTokenId\"=at.id where aat.\"tokenType\"='PASSWORD_RESET_TOKEN'"),
    ("/auth/validate-password-reset-token", "validatePasswordResetToken",
     'query{ validatePasswordResetToken(passwordResetToken: "junkjunkjunk") { email hasPassword id } }',
     "shape"),
    ("/auth/update-password-via-reset-token", "updatePasswordViaResetToken",
     'mutation{ updatePasswordViaResetToken(passwordResetToken: "junkjunkjunk", newPassword: "SuperSecret456") { __typename } }',
     "shape"),
    ("/auth/verify-email", "verifyEmailAndGetLoginToken",
     'mutation{ verifyEmailAndGetLoginToken(emailVerificationToken: "junkjunkjunk", email: "%s", origin: "%s") { loginToken workspaceUrls } }'
     % (EMAIL, ORIGIN), "shape"),
    ("/auth/resend-email-verification-token", "resendEmailVerificationToken",
     'mutation{ resendEmailVerificationToken(email: "%s", origin: "%s") { __typename } }' % (EMAIL, ORIGIN),
     "shape"),
    ("/auth/workspace-from-invite-hash", "findWorkspaceFromInviteHash",
     'query{ findWorkspaceFromInviteHash(inviteHash: "%s") { id displayName } }' % INVITE,
     "shape"),
]

print("%-42s %-32s %s" % ("path", "root op", "live answer"))
results = {}
for path, op, doc, note in CASES:
    ans = gql(doc)
    if "errors" in ans:
        verdict = "ERROR: " + (ans["errors"][0].get("message") or "")[:110]
    else:
        data = ans.get("data") or {}
        val = data.get(op)
        if val is None:
            verdict = "NULL (skeleton: no handler result)"
        elif isinstance(val, dict):
            nonnull = [k for k, v in val.items() if v not in (None, [], {})]
            verdict = "FIELD-LEVEL: %s" % (", ".join(
                "%s=%s" % (k, json.dumps(val[k])[:60]) for k in nonnull) or "all null/empty")
        else:
            verdict = "SCALAR: %s" % json.dumps(val)[:80]
    results[path] = {"op": op, "answer": ans, "verdict": verdict, "note": note}
    print("%-42s %-32s %s" % (path, op, verdict))

json.dump(results, open("/tmp/auth-port-functional.json", "w"), indent=1)
