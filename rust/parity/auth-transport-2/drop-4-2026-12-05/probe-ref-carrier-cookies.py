#!/usr/bin/env python3
"""Cookie contract on the reference's GraphQL auth carriers, measured on the REJECTION path only.

Every payload here is invalid by construction (an empty input, a 32-char literal that cannot be a
minted token), so no row can be written on the reference: the resolver refuses before it reaches a
writer. The success path is deliberately not probed — signing a real user up on the reference
persists a workspace and a user, and this lane treats the reference as read-only.
"""
import json
import urllib.request
import urllib.error

REF = "http://127.0.0.1:3001"
LOGGED = []

LEGSET = [
    ("signUp", "mutation { signUp(input: {}) }", "empty input cannot create anything"),
    ("signOut", "mutation { signOut }", "no credential presented"),
    ("renewToken", "mutation { renewToken(input: {token: \"not-a-real-token\"}) }", "token cannot resolve"),
    ("getAuthTokensFromLoginToken",
     "mutation { getAuthTokensFromLoginToken(input: {loginToken: \"00000000001111111111222222222233\"}) }",
     "a literal this long can never be a minted login token"),
    ("getAuthTokensFromOTP",
     "mutation { getAuthTokensFromOTP(input: {otp: \"000000\", email: \"nobody@nudge.invalid\"}) }",
     "no such user, so no token can be issued"),
    ("initiateOTPProvisioning", "mutation { initiateOTPProvisioning }", "provisioning needs a session"),
    ("initiateOTPProvisioning(query form)", "query { initiateOTPProvisioning }", "which operation the reference declares"),
]


def gql(query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(REF + "/metadata", data=body,
                                 headers={"content-type": "application/json"}, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, dict(r.headers), r.read(2000).decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, dict(e.headers), e.read(2000).decode("utf-8", "replace")
    except Exception as e:  # noqa: BLE001
        return None, {}, f"{type(e).__name__}: {e}"


print("=== REFERENCE /metadata auth carriers, rejection path only (nothing here can write a row)")
for root, query, why in LEGSET:
    st, hdr, body = gql(query)
    try:
        parsed = json.loads(body)
    except json.JSONDecodeError:
        parsed = {}
    errs = parsed.get("errors") or []
    code = errs[0].get("extensions", {}).get("code") if errs else None
    sub = errs[0].get("extensions", {}).get("subCode") if errs else None
    msg = errs[0].get("message") if errs else None
    print(f"  {root:32s} http={st} set-cookie={hdr.get('set-cookie') or hdr.get('Set-Cookie')}")
    if errs:
        print(f"      code={code} subCode={sub} message={str(msg)[:90]}")
    elif parsed:
        print(f"      data={json.dumps(parsed.get('data'))[:110]}")
    else:
        print(f"      unparseable_head={body[:110]}")
    print(f"      why-safe={why}")
