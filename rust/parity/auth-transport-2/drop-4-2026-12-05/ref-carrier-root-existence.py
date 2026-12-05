import json
import subprocess

H = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
OPS = ["signUp", "signUpInNewWorkspace", "getAuthTokensFromLoginToken",
       "renewAuthenticationTokensFromLoginToken", "renewAuthenticationToken",
       "revokeAuthenticationToken", "revokeSession", "initiateOTPProvisioning",
       "verifyOTP", "disableOTPGenerateBackupCodes", "generateRecoveryCodes",
       "disableOTPMethod", "createApiToken", "revokeApiToken", "sendInvitations"]

for op in OPS:
    q = 'mutation { %s(input: {}) { __typename } }' % op
    out = subprocess.run(
        ["curl", "-sS", "-m", "20", "-X", "POST", "http://127.0.0.1:3001/metadata",
         "-H", "content-type: application/json", "-H", "origin: http://" + H,
         "-d", json.dumps({"query": q})],
        capture_output=True, text=True).stdout
    try:
        d = json.loads(out)
    except Exception:
        print("%-42s UNPARSED %s" % (op, out[:90].replace("\n", " ")))
        continue
    msgs = [e.get("message", "") for e in (d.get("errors") or [])]
    absent = any(m.startswith('Cannot query field "%s" on type "Mutation"' % op) for m in msgs)
    print("%-42s %s  %s" % (op, "ABSENT " if absent else "PRESENT",
                            (msgs[0] if msgs else "no error")[:110]))
