"""Read-only premise check for the differ op-extra fix (2026-12-05).

The reference hides `search` from its core __schema but is believed to SERVE it; the
three file/permission roots are believed ABSENT from core (metadata-only). This proves
which case each root is, so the behaviour-probe leg can suppress exactly the search row
(op-extra 4 -> 3) and keep the other three. No credential is written to disk.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
creds = json.load(open("/tmp/nudge-ref-creds.json"))


def call(path, query, token=None):
    headers = {"content-type": "application/json", "host": REF_HOST}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(
        REF + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        try:
            return json.loads(err.read().decode("utf-8", "replace"))
        except Exception:
            return {"_raw": err.read().decode("utf-8", "replace")[:300]}


# Sign in on /metadata (public carrier) to obtain a core access token.
si = call(
    "/metadata",
    'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }'
    % (creds["email"], creds["password"]),
)
login_token = None
try:
    login_token = si["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]["loginToken"]
except (KeyError, TypeError, IndexError):
    pass

token = None
if login_token:
    ex = call(
        "/metadata",
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "http://127.0.0.1:3001") { tokens { accessOrWorkspaceAgnosticToken { token } } } }'
        % login_token,
    )
    try:
        token = ex["data"]["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
    except (KeyError, TypeError):
        token = None

report = {"gotToken": bool(token), "roots": {}}
for probe in [
    ("search", 'query { search(searchInput: "initech", includedObjectNameSingulars: ["company"], excludedObjectNameSingulars: []) { __typename } }'),
    ("recordPermissions", "query { recordPermissions { __typename } }"),
    ("createFileUpload", "query { createFileUpload { __typename } }"),
    ("completeFileUpload", "query { completeFileUpload { __typename } }"),
]:
    name, q = probe
    body = call("/graphql", q, token=token)
    msgs = [e.get("message", "") for e in (body.get("errors") or [])]
    cannot = any(('Cannot query field "%s"' % name) in m for m in msgs)
    report["roots"][name] = {
        "served": not cannot,
        "cannotQueryField": cannot,
        "errorMessages": [m[:160] for m in msgs],
        "hasData": bool(body.get("data")),
    }

print(json.dumps(report, indent=2, sort_keys=True))
with open("rust/parity/meta-converge-2/op-extra-placement/reference-core-behaviour.json", "w") as fh:
    json.dump(report, fh, indent=2, sort_keys=True)
print("wrote reference-core-behaviour.json")
