#!/usr/bin/env python3
"""Reference half of the /auth/login-token pair — read-only.

Introspects the LoginToken type, then calls the root anonymously with an email that does not exist on
the reference. An unknown email cannot touch a user row, so no reference record is written; the claim
this produces is that the root is reachable and anonymous, and what its refusal contract looks like.
"""
import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("REF", "http://127.0.0.1:3001")
TOKEN = json.load(open(os.environ.get("REF_TOKEN", "/tmp/ci-ref-token.json")))["token"]
ORIGIN = json.load(open("/tmp/nudge-ref-creds.json"))["origin"]
HOST = urllib.parse.urlparse(ORIGIN).hostname
QUERY = (
    "mutation($email:String!,$password:String!,$origin:String!){ getLoginTokenFromCredentials"
    "(email:$email,password:$password,origin:$origin){ loginToken{ token expiresAt } } }"
)


def post(payload, token=None):
    headers = {"content-type": "application/json", "host": HOST, "origin": ORIGIN}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(REF + "/metadata", data=json.dumps(payload).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:200]


def show(label, status, body):
    errs = body.get("errors") if isinstance(body, dict) else None
    if errs:
        ext = errs[0].get("extensions", {})
        print("REF  %-34s http=%s code=%s sub=%s msg=%s data=%s"
              % (label, status, ext.get("code"), ext.get("subCode"),
                 errs[0].get("message", "")[:52], body.get("data")))
    else:
        keys = sorted((body.get("data") or {}).keys()) if isinstance(body, dict) else body
        print("REF  %-34s http=%s data_keys=%s" % (label, status, keys))


def main():
    st, body = post({"query": 'query{ __type(name:"LoginToken"){ name fields{ name type{ kind name ofType{ name } } } } }'})
    node = ((body.get("data") or {}).get("__type") if isinstance(body, dict) else None) or {}
    print("REF LoginToken type http=%s fields=%s"
          % (st, [(f["name"], f["type"].get("name") or f["type"].get("kind")) for f in node.get("fields", [])]))
    for label, variables in [
        ("unknown email, anonymous", {"email": "nobody-not-seeded@refhq.test", "password": "wrong-by-construction", "origin": ORIGIN}),
        ("unknown email, with token", {"email": "nobody-not-seeded@refhq.test", "password": "wrong-by-construction", "origin": ORIGIN}),
        ("loopback origin, unknown email", {"email": "nobody-not-seeded@refhq.test", "password": "wrong-by-construction", "origin": "http://127.0.0.1:3001"}),
    ]:
        use_token = "with token" in label
        st, body = post({"query": QUERY, "variables": variables}, TOKEN if use_token else None)
        show(label, st, body)


if __name__ == "__main__":
    main()
