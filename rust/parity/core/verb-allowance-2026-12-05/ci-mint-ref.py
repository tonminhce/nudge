#!/usr/bin/env python3
"""Mint a short-lived read token for the running reference; prints no token material.

The reference access token lives thirty minutes, so every capture script in this directory is
re-run from a fresh mint rather than a cached file.
"""
import base64
import json
import time
import urllib.error
import urllib.request

CREDS = json.load(open("/tmp/nudge-ref-creds.json"))
HOST = CREDS["origin"].split("//", 1)[1]
ORIGIN = CREDS["origin"]


def post(path, query):
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + path,
        data=json.dumps({"query": query}).encode(),
        method="POST",
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", HOST)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode())
    except urllib.error.HTTPError as err:
        return {"errors": [{"message": "http %s %s" % (err.code, err.read()[:120].decode("utf8", "replace"))}]}


LOGIN = ('mutation { getLoginTokenFromCredentials(email: "%s", password: "%s", origin: "%s") '
         "{ loginToken { token } } }" % (CREDS["email"], CREDS["password"], ORIGIN))
EXCHANGE = ('mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
            "{ tokens { accessOrWorkspaceAgnosticToken { token expiresAt } } } }" % ("LOGIN", ORIGIN))

login = post("/metadata", LOGIN)
login_token = ((login.get("data") or {}).get("getLoginTokenFromCredentials") or {}).get("loginToken", {}).get("token")
if not login_token:
    print("MINT=LOGIN_FAILED errors=%s" % str(login.get("errors"))[:200])
    raise SystemExit(1)

exchanged = post("/metadata", EXCHANGE.replace("LOGIN", login_token))
tokens = ((exchanged.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens") or {}
access = (tokens.get("accessOrWorkspaceAgnosticToken") or {}).get("token")
if not access:
    print("MINT=EXCHANGE_FAILED errors=%s" % str(exchanged.get("errors"))[:200])
    raise SystemExit(1)

claims = json.loads(base64.urlsafe_b64decode(access.split(".")[1] + "=="))
with open("/tmp/ci-ref-token.json", "w") as handle:
    json.dump({"token": access, "exp": claims.get("exp"), "minted": int(time.time()),
               "origin": ORIGIN, "workspaceHost": HOST}, handle)

probe_req = urllib.request.Request("http://127.0.0.1:3001/graphql",
                                   data=json.dumps({"query": "{ __schema { queryType { name } } }"}).encode(),
                                   method="POST")
probe_req.add_header("Content-Type", "application/json")
probe_req.add_header("Host", HOST)
probe_req.add_header("Authorization", "Bearer " + access)
with urllib.request.urlopen(probe_req, timeout=30) as resp:
    probe = json.loads(resp.read().decode())
print("MINT=OK len=%d queryType=%s errors=%s" % (
    len(access), ((probe.get("data") or {}).get("__schema") or {}).get("queryType"),
    str(probe.get("errors"))[:120]))
