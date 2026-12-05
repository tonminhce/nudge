"""Reference session-cookie behaviour on the GraphQL auth carriers (corrected Block B).

Reads only HTTP response headers. Records each Set-Cookie NAME and attributes
(Path, Domain, Max-Age/Expires, HttpOnly, Secure, SameSite) but REDACTS every
value, so no credential reaches the capture. The question is whether the
reference's GraphQL carriers (signIn, getAuthTokensFromLoginToken, signOut) emit
a cookie at all, since the four REST auth paths are being removed.
"""

import json
import re
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
creds = json.load(open("/tmp/nudge-ref-creds.json"))
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
ORIGIN = creds["origin"]

VALUE_ATTR = re.compile(r"^([A-Za-z0-9_-]+)=")
KEEP_ATTRS = ("path", "domain", "max-age", "expires", "httponly", "secure", "samesite", "priority")


def redact(set_cookie):
    m = VALUE_ATTR.match(set_cookie)
    name = m.group(1) if m else "?"
    attrs, flags = {}, []
    for part in set_cookie.split(";")[1:]:
        part = part.strip()
        low = part.lower()
        if low in ("httponly", "secure"):
            flags.append(low)
        else:
            kv = part.split("=", 1)
            if len(kv) == 2 and kv[0].strip().lower() in KEEP_ATTRS:
                attrs[kv[0].strip().lower()] = kv[1].strip()
    return {"name": name, "value": "<REDACTED>", "attrs": attrs, "flags": flags}


def call_full(path, query, token=None, send_origin=True):
    headers = {"content-type": "application/json", "host": REF_HOST}
    if send_origin:
        headers["origin"] = ORIGIN
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(REF + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode("utf-8", "replace")), resp.headers, resp.status
    except urllib.error.HTTPError as err:
        try:
            b = json.loads(err.read().decode("utf-8", "replace"))
        except Exception:
            b = {}
        return b, err.headers, err.code


def cookies_of(headers):
    raw = headers.get_all("Set-Cookie") or []
    return len(raw), [redact(c) for c in raw]


results = {}

# ONE signIn (real) -> loginToken + Set-Cookie observation
si_body, si_hdr, si_status = call_full(
    "/metadata",
    'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }'
    % (creds["email"], creds["password"]),
    send_origin=False,
)
n, cs = cookies_of(si_hdr)
results["signIn"] = {"http": si_status, "setCookieCount": n, "cookies": cs, "hasData": bool(si_body.get("data")), "errorMessages": [e.get("message") for e in (si_body.get("errors") or [])]}
print("signIn /metadata -> http=%s setCookie=%d %s data=%s err=%s" % (si_status, n, json.dumps(cs), results["signIn"]["hasData"], results["signIn"]["errorMessages"]))

login_token = ws_id = None
try:
    aw = si_body["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]
    login_token, ws_id = aw["loginToken"], aw["id"]
except (KeyError, TypeError, IndexError):
    pass

if login_token:
    ex_body, ex_hdr, ex_status = call_full(
        "/metadata",
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") { tokens { accessOrWorkspaceAgnosticToken { token } refreshToken { token } } } }'
        % (login_token, ORIGIN),
        send_origin=False,
    )
    n, cs = cookies_of(ex_hdr)
    access = None
    try:
        access = ex_body["data"]["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
    except (KeyError, TypeError):
        pass
    results["getAuthTokensFromLoginToken"] = {"http": ex_status, "setCookieCount": n, "cookies": cs, "hasToken": bool(access)}
    print("getAuthTokensFromLoginToken -> http=%s setCookie=%d %s hasToken=%s" % (ex_status, n, json.dumps(cs), bool(access)))

    so_body, so_hdr, so_status = call_full("/metadata", "mutation { signOut }", token=access, send_origin=False)
    n, cs = cookies_of(so_hdr)
    results["signOut"] = {"http": so_status, "setCookieCount": n, "cookies": cs, "errorMessages": [e.get("message") for e in (so_body.get("errors") or [])]}
    print("signOut -> http=%s setCookie=%d %s err=%s" % (so_status, n, json.dumps(cs), results["signOut"]["errorMessages"]))
else:
    results["note"] = "loginToken unavailable; signIn did not return a workspace"

# The origin gate: a present-but-disallowed Origin header makes the reference
# refuse the carrier outright (data=None) instead of setting a cookie.
gs_body, gs_hdr, gs_status = call_full(
    "/metadata",
    'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }'
    % (creds["email"], creds["password"]),
    send_origin=True,
)
n, cs = cookies_of(gs_hdr)
results["signIn_withOriginHeader"] = {"http": gs_status, "setCookieCount": n, "cookies": cs, "hasData": bool(gs_body.get("data")), "errorMessages": [e.get("message") for e in (gs_body.get("errors") or [])]}
print("signIn WITH origin header -> http=%s setCookie=%d data=%s err=%s" % (gs_status, n, results["signIn_withOriginHeader"]["hasData"], results["signIn_withOriginHeader"]["errorMessages"]))

with open("rust/parity/meta-converge-2/session-cookie/reference-cookie-behaviour.json", "w") as fh:
    json.dump(results, fh, indent=2, sort_keys=True)
print("\nwrote reference-cookie-behaviour.json (all values REDACTED)")
