#!/usr/bin/env python3
"""Does the REFERENCE resolve a workspace from the origin argument the way the port does?

Read-only against http://127.0.0.1:3001. Every leg uses an email that cannot match a row and a
password that cannot match, so no mutation is accepted and no reference row can be written; the
answer being compared is the error code, which is what shows whether origin resolution happens
before or after the credential lookup. Prints codes and messages only, never a credential value.
"""
import json
import urllib.error
import urllib.request

REF_CREDS = json.load(open("/tmp/nudge-ref-creds.json"))
REF_ORIGIN = REF_CREDS["origin"]
REF_BASE = "http://127.0.0.1:3001"

Q = ("mutation($e:String!,$p:String!,$o:String!){ getLoginTokenFromCredentials(email:$e,password:$p,origin:$o)"
     "{ loginToken{ token expiresAt } } }")


def call(query, variables):
    host = None
    url = REF_BASE + "/metadata"
    if ".localhost" in REF_ORIGIN:
        host = REF_ORIGIN.split("://", 1)[1]
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host
    req = urllib.request.Request(url, data=json.dumps({"query": query, "variables": variables}).encode(),
                                 headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:200]


def report(label, origin):
    st, body = call(Q, {"e": "nobody-not-seeded@nudge.test", "p": "wrong-by-construction", "o": origin})
    codes = subs = msgs = "-"
    if isinstance(body, dict) and body.get("errors"):
        codes = [e.get("extensions", {}).get("code") for e in body["errors"]]
        subs = [e.get("extensions", {}).get("subCode") for e in body["errors"]]
        msgs = [e.get("message", "")[:60] for e in body["errors"]]
    print("REF %-34s origin=%-52s http=%s code=%s sub=%s msg=%s"
          % (label, origin, st, codes, subs, msgs))


report("loopback origin", "http://127.0.0.1:3001")
report("workspace origin (creds file)", REF_ORIGIN)
report("bogus ws- label", "http://ws-doesnotexist.localhost:3001")
report("bare localhost, no ws label", "http://localhost:3001")
report("empty origin", "")
