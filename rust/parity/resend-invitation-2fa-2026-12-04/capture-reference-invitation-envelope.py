"""Capture the reference envelope for the two legs folded in this batch.

`resendWorkspaceInvitation` is the root that moved out of STUB_ROOTS, so its refusal shape is the
contract the port must answer. The leg is invalid by construction: a syntactically valid uuid that
belongs to no `core."appToken"` row, so the reference raises before it can queue an invitation. The
`findWorkspaceInvitations` census is printed around the run so a surprise mutation is visible.

The two-factor legs cannot be produced by a read-only probe: reaching
TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED means enrolling a method on the reference user, which
is a write. Those legs are therefore recorded as the nearest unauthenticated refusal the same token
stage does produce, plus the port-side capture that shows the bug this batch fixes.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

BASE = "http://127.0.0.1:3001"
TOKEN_FILE = "/tmp/mc-inv-token.json"

token = json.load(open(TOKEN_FILE))["token"]
origin = "http://" + json.load(open(TOKEN_FILE))["origin"].split("://", 1)[1]
dead_app_token_id = "00000000-0000-4000-8000-000000000000"


def post(path, document, auth=True):
    body = json.dumps({"query": document}).encode()
    req = urllib.request.Request(BASE + path, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", urllib.parse.urlparse(origin).netloc)
    if auth:
        req.add_header("Authorization", "Bearer " + token)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, resp.headers.get("Content-Type"), resp.read().decode(
                "utf-8", "replace"
            )
    except urllib.error.HTTPError as err:
        return err.code, err.headers.get("Content-Type"), err.read().decode("utf-8", "replace")


def show(label, path, document, auth=True):
    status, ctype, raw = post(path, document, auth)
    parsed = json.loads(raw)
    errors = parsed.get("errors") or []
    print("LEG %s" % label)
    print("  plane=%s http=%s content-type=%r" % (path, status, ctype))
    print("  data=%s" % json.dumps(parsed.get("data"), sort_keys=True)[:200])
    for error in errors:
        ext = error.get("extensions") or {}
        print("  message=%r" % error.get("message"))
        print("  code=%r subCode=%r" % (ext.get("code"), ext.get("subCode")))
        print("  userFriendlyMessage=%s" % json.dumps(
            ext.get("userFriendlyMessage"), sort_keys=True))
        print("  otherExtensionKeys=%s" % ",".join(sorted(
            k for k in ext if k not in ("code", "subCode", "userFriendlyMessage", "serviceName"))))
        print("  raw-extensions=%s" % json.dumps(ext, sort_keys=True)[:300])


def census():
    _, _, raw = post("/metadata", 'query { findWorkspaceInvitations { id } }')
    return raw[:220]


print("census-before: %s" % census())
show("resendWorkspaceInvitation-dead-app-token-id", "/metadata",
     'mutation { resendWorkspaceInvitation(appTokenId: "%s") { result { id } errors } }'
     % dead_app_token_id)
show("resendWorkspaceInvitation-empty-app-token-id", "/metadata",
     'mutation { resendWorkspaceInvitation(appTokenId: "") { result { id } errors } }')
show("resendWorkspaceInvitation-anonymous", "/metadata",
     'mutation { resendWorkspaceInvitation(appTokenId: "%s") { result { id } errors } }'
     % dead_app_token_id, auth=False)
show("metadata-root-without-a-credential", "/metadata", 'query { currentUser { id } }', auth=False)
show("core-plane-without-a-credential", "/graphql", 'query { people { totalCount } }', auth=False)
print("census-after: %s" % census())
