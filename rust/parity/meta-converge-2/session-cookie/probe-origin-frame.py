"""Read-only: capture the reference's FULL disallowed-Origin refusal frame on the
/metadata signIn carrier (extensions.code/subCode/userFriendlyMessage + top-level
data). No token reaches this frame, so nothing needs redaction. Complements
reference-cookie-behaviour.json, which only stored errorMessages.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
creds = json.load(open("/tmp/nudge-ref-creds.json"))
ORIGIN = creds["origin"]

query = (
    'mutation { signIn(email: "%s", password: "%s") '
    "{ availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }"
    % (creds["email"], creds["password"])
)


def call(send_origin):
    headers = {"content-type": "application/json", "host": REF_HOST}
    if send_origin:
        headers["origin"] = ORIGIN
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8", "replace")), dict(resp.headers)
    except urllib.error.HTTPError as err:
        try:
            body = json.loads(err.read().decode("utf-8", "replace"))
        except Exception:
            body = {}
        return err.code, body, dict(err.headers)


status, body, hdrs = call(send_origin=True)
set_cookies = [v for k, v in hdrs.items() if k.lower() == "set-cookie"]
errors = body.get("errors") or []
out = {
    "http": status,
    "data": body.get("data"),
    "hasData": bool(body.get("data")),
    "errorCount": len(errors),
    "firstError": errors[0] if errors else None,
    "setCookieCount": len(set_cookies),
}
print(json.dumps(out, indent=2, sort_keys=True))
with open("rust/parity/meta-converge-2/session-cookie/reference-origin-refusal-frame.json", "w") as fh:
    json.dump(out, fh, indent=2, sort_keys=True)
print("wrote reference-origin-refusal-frame.json")
