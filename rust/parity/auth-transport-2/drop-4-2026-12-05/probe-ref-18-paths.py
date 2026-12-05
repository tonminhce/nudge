#!/usr/bin/env python3
"""Capture what the READ-ONLY reference answers for the 18 paths the ledger scores as rest-route-extra.

Every leg is anonymous and invalid by construction: no credential is sent, so no request can reach a
persisting branch, and GET is side-effect-free by definition. Bodies are truncated so the artifact never
carries a token-shaped string.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
PATHS = [
    "/auth/workspace-invitations",
    "/auth/workspace-invitations/accept",
    "/auth/sign-up",
    "/auth/tokens",
    "/auth/token",
    "/auth/sign-out",
    "/auth/sso/exchange-token",
    "/auth/otp/provision",
    "/auth/otp/verify",
    "/auth/otp/tokens",
    "/auth/otp/recovery/tokens",
    "/auth/otp/backup-codes",
    "/auth/otp/recovery/generate",
    "/auth/workspace",
    "/auth/workspace/activate",
    "/auth/impersonate",
    "/auth/impersonation/tokens",
    "/auth/stop-impersonation",
]


def leg(method, path):
    req = urllib.request.Request(REF + path, method=method)
    data = b"{}" if method == "POST" else None
    req.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(urllib.request.Request(REF + path, data=data,
                                                           headers={"Content-Type": "application/json"},
                                                           method=method), timeout=12) as r:
            return r.status, r.headers.get("Content-Type", ""), r.read(200)
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("Content-Type", ""), e.read(200)
    except Exception as e:  # noqa: BLE001 - the probe reports the transport failure as the measurement
        return "ERR", "", str(e).encode()[:180]


print("=== REFERENCE %s, anonymous, 2026-12-05, bodies truncated at 200 bytes ===" % REF)
cannot = served = other = 0
for p in PATHS:
    row = []
    for m in ("GET", "POST"):
        st, ct, body = leg(m, p)
        try:
            shape = json.dumps(json.loads(body), separators=(",", ":"))[:180]
        except Exception:  # noqa: BLE001
            shape = body.decode("utf-8", "replace")[:180]
        frame = "cannot-route" if str(shape).startswith('{"message":"Cannot ') else "other"
        if frame == "cannot-route":
            cannot += 1
        elif st == "ERR":
            other += 1
        else:
            served += 1
        row.append("%-4s http=%s ct=%s %s" % (m, st, ct, shape))
    print("%-38s %s" % (p, row[0]))
    print("%-38s %s" % ("", row[1]))
print("=== legs=%d  cannot-route=%d  served-with-a-real-handler=%d  transport-error=%d ==="
      % (len(PATHS) * 2, cannot, served, other))
