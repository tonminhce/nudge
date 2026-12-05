#!/usr/bin/env python3
"""Reference answer for the four REST paths this branch drops.

The ledger's closure rule needs a pair per route: the port's answer after the drop (see
../after-capture-2026-12-05/port-after-2026-12-05.txt) and the reference's answer for the same path
and method. The carrier-scan capture listed 25 /auth/* paths and none of these four are in it, and the
roles capture's REST legs never made it into its output file, so the reference side was assumed rather
than measured.

Both verbs are probed: /auth/me and /auth/roles were GETs on the port, /auth/login-token and
/auth/workspace-invitations/resend were POSTs, and a router that only lacks a POST handler can still
answer a GET.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]
PATHS = [
    ("GET", "/auth/roles"),
    ("POST", "/auth/roles"),
    ("GET", "/auth/me"),
    ("POST", "/auth/me"),
    ("POST", "/auth/login-token"),
    ("GET", "/auth/login-token"),
    ("POST", "/auth/workspace-invitations/resend"),
    ("GET", "/auth/workspace-invitations/resend"),
]


def rest(method, path):
    req = urllib.request.Request(
        REF + path,
        data=b"{}" if method == "POST" else None,
        headers={"authorization": "Bearer " + TOKEN, "content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, r.headers.get("content-type"), r.read().decode()[:150]
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), e.read().decode()[:150]
    except Exception as e:  # noqa: BLE001
        return "ERR", "-", repr(e)[:120]


print("TOKEN len=%d" % len(TOKEN))
for method, path in PATHS:
    st, ct, body = rest(method, path)
    print("%-5s %-40s http=%-4s ct=%-32s body=%s" % (method, path, st, str(ct)[:32], body.replace("\n", " ")))
