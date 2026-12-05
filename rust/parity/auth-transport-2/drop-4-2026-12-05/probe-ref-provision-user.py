import json
import urllib.request

REF = "http://127.0.0.1:3001/metadata"


def post(query, variables=None, token=None):
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    data = json.dumps(body).encode()
    req = urllib.request.Request(REF, data=data, method="POST")
    req.add_header("content-type", "application/json")
    if token:
        req.add_header("authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=20) as res:
            return res.status, res.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", "replace")


def frame(status, raw):
    try:
        parsed = json.loads(raw)
    except ValueError:
        return "http=%s non-json %s" % (status, raw[:120])
    errors = parsed.get("errors") or []
    if not errors:
        return "http=%s data=%s" % (status, json.dumps(parsed.get("data"))[:160])
    parts = []
    for err in errors:
        ext = err.get("extensions") or {}
        parts.append(
            "http=%s code=%s subCode=%s message=%s"
            % (
                status,
                ext.get("code"),
                ext.get("subCode"),
                (err.get("message") or "")[:150],
            )
        )
    return " | ".join(parts)


CASES = [
    (
        "anonymous provision-user",
        "mutation { initiateOTPProvisioningForAuthenticatedUser { uri } }",
    ),
    (
        "unknown selection field",
        "mutation { initiateOTPProvisioningForAuthenticatedUser { zzzNotAField } }",
    ),
    (
        "selection with no fields",
        "mutation { initiateOTPProvisioningForAuthenticatedUser }",
    ),
    (
        "control: unknown root",
        "mutation { zzzDefinitelyNotARootField { uri } }",
    ),
    (
        "control: unknown arg on a writing sibling",
        "mutation { initiateOTPProvisioning(zzzNotAnArg: 1) { uri } }",
    ),
]

for label, query in CASES:
    status, raw = post(query)
    print("%-32s %s" % (label, frame(status, raw)))
    print("%-32s raw=%s" % ("", raw[:400].replace("\n", " ")))
    print("")
