#!/usr/bin/env python3
"""Read-only reference probe: the GraphQL carriers behind the port's REST /auth routes.

Introspection only (no mutation is ever sent to :3001, so the reference database keeps its rows),
plus a GET probe per REST path to show the reference has no controller there.
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

REF = os.environ.get("REF", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ci-ref-token.json")

CARRIERS = {
    "Mutation": [
        "getLoginTokenFromCredentials",
        "getAuthTokensFromLoginToken",
        "signIn",
        "signUp",
        "renewToken",
        "signOut",
        "verifyEmailAndGetLoginToken",
        "resendWorkspaceInvitation",
        "createApiKey",
        "generateApiKeyToken",
        "revokeApiKey",
        "deleteWorkspaceInvitation",
        "sendInvitations",
        "getAuthTokensFromSSOExchangeToken",
    ],
    "Query": [
        "currentUser",
        "currentWorkspace",
        "getRoles",
        "twoFactorAuthenticationBackupCodeStatus",
    ],
}

TYPES = "{ kind name ofType { kind name ofType { kind name ofType { name } } } }"
QUERY = (
    "query($n:String!){ __type(name:$n){ name kind fields{ name args{ name }"
    " args{ name type " + TYPES + " } type " + TYPES + " } } }"
)

REST_PATHS = [
    "/auth/login-token",
    "/auth/tokens",
    "/auth/token",
    "/auth/sign-out",
    "/auth/sign-up",
    "/auth/me",
    "/auth/roles",
    "/auth/api-keys",
    "/auth/sso/exchange-token",
    "/auth/otp/provision",
]


def render(t):
    if t is None:
        return "?"
    if t.get("name"):
        return t["name"]
    inner = render(t.get("ofType"))
    if t.get("kind") == "LIST":
        return "[%s]" % inner
    if t.get("kind") == "NON_NULL":
        return "%s!" % inner
    return inner


def post(path, payload, token, host):
    req = urllib.request.Request(
        REF + path,
        data=json.dumps(payload).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": host,
            "origin": "http://%s" % host,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        body = e.read().decode()[:200]
        return e.code, body


def get(path, host):
    req = urllib.request.Request(REF + path, headers={"host": host}, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.headers.get("content-type"), r.read().decode()[:160]
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), e.read().decode()[:160]
    except Exception as e:  # noqa: BLE001
        return "ERR", "-", str(e)[:120]


def main():
    creds = json.load(open(TOKEN_FILE))
    token = creds["token"]
    ref_creds = json.load(open("/tmp/nudge-ref-creds.json"))
    host = urllib.parse.urlparse(ref_creds["origin"]).hostname
    out = {}
    for kind, names in CARRIERS.items():
        status, body = post("/metadata", {"query": QUERY, "variables": {"n": kind}}, token, host)
        if not isinstance(body, dict) or "data" not in body or not body["data"].get("__type"):
            print("%s %s -> INCONCLUSIVE http=%s %s" % ("INTROSPECT", kind, status, str(body)[:220]))
            sys.exit(2)
        fields = {f["name"]: f for f in body["data"]["__type"]["fields"]}
        for name in names:
            f = fields.get(name)
            if f is None:
                print("REF  %-9s %-52s ABSENT" % (kind, name))
                continue
            args = ["%s:%s" % (a["name"], render(a["type"])) for a in f["args"]]
            print("REF  %-9s %-52s args=%d (%s) -> %s" % (kind, name, len(args), ", ".join(args), render(f["type"])))
        out[kind] = {n: fields.get(n) for n in names}
    print()
    for p in REST_PATHS:
        status, ctype, snippet = get(p, host)
        print("REF  GET %-32s http=%s ct=%s %s" % (p, status, ctype, snippet.replace("\n", " ")[:90]))
    json.dump(out, open("/tmp/ref-carriers-2026-12-05.json", "w"), indent=1)


if __name__ == "__main__":
    main()
