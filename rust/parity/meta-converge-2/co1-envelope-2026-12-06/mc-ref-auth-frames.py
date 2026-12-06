#!/usr/bin/env python3
"""Key-set legs the existing captures do not hold: no credential, a garbage signature, and a
wrong-audience token. Read surfaces only, so nothing can be written."""
import json
import urllib.request

ORIGIN = "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
QUERY = 'query { __type(name: "Webhook") { name kind } }'


def post(token, label):
    headers = {"content-type": "application/json", "host": "ws-17jjf9u2w16ju9hkk0noxopgi.localhost"}
    if token is not None:
        headers["authorization"] = token
    req = urllib.request.Request(
        "http://127.0.0.1:3001/metadata",
        data=json.dumps({"query": QUERY}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            body = json.loads(resp.read().decode())
    except Exception as err:  # noqa: BLE001
        print("%-22s TRANSPORT %s" % (label, err))
        return
    errs = body.get("errors") or []
    if not errs:
        print("%-22s no-errors data=%s" % (label, str(body.get("data"))[:60]))
        return
    ext = errs[0].get("extensions") or {}
    print("%-22s keys=%s code=%s subCode=%s ufm_is_object=%s msg=%s" % (
        label, sorted(ext), ext.get("code"), ext.get("subCode"),
        isinstance(ext.get("userFriendlyMessage"), dict),
        str(errs[0].get("message"))[:52]))


with open("/tmp/ref-token-creds.json") as handle:
    fresh = json.load(handle)["token"]

post(None, "no-credential")
post("Bearer not.a.jwt", "garbage-signature")
post("Bearer " + fresh + "x", "tampered-signature")
post(fresh, "fresh-bearer-alive")
print("ORIGIN=%s" % ORIGIN)
