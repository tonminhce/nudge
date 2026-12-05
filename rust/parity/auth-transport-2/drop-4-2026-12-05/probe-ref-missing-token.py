#!/usr/bin/env python3
"""Re-measure the missing-credential premise on both planes, raw (no JSON re-serialization).

The brief states the reference answers 401 for /auth/me without a token while the port answers 403. This
captures what each side actually writes on the wire, byte for byte, for the paths that claim is about.
Every leg is anonymous, so nothing can write a row on the reference.

Reading the body with json.dumps would add a space after each colon and destroy the byte comparison, so
each answer is printed raw and its exact bytes are counted separately.
"""
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3000"
PATHS = [
    ("/auth/me", "GET"),
    ("/auth/me", "POST"),
    ("/auth/roles", "GET"),
    ("/auth/login-token", "POST"),
    ("/auth/api-keys", "POST"),
    ("/auth/api-keys/token", "POST"),
    ("/auth/api-keys/revoke", "POST"),
    ("/auth/workspace-invitations/delete", "POST"),
    ("/auth/otp/backup-codes/status", "GET"),
    ("/auth/otp/method/delete", "POST"),
    ("/auth/sign-out", "POST"),
    ("/rest/people", "GET"),
]


def raw(base, path, method):
    req = urllib.request.Request(
        base + path,
        data=b"{}" if method == "POST" else None,
        headers={"content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.headers.get("content-type"), r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), e.read().decode()
    except Exception as e:  # noqa: BLE001
        return "ERR", "", str(e)[:120]


for base, label in ((REF, "REFERENCE"), (PORT, "PORT")):
    print("=== %s %s ===" % (label, base))
    for path, method in PATHS:
        st, ct, body = raw(base, path, method)
        print("%-4s %-40s http=%-4s ct=%-34s raw=%s" % (method, path, st, ct, body[:150].replace("\n", " ")))
    print()

print("=== byte comparison for the paths both planes answer ===")
for path, method in PATHS:
    rst, rct, rbody = raw(REF, path, method)
    pst, pct, pbody = raw(PORT, path, method)
    same_status = rst == pst
    same_body = rbody == pbody
    same_ct = rct == pct
    print(
        "%-4s %-40s status=%s body=%s content_type=%s%s"
        % (
            method,
            path,
            "MATCH" if same_status else "DIFFER(%s/%s)" % (rst, pst),
            "MATCH" if same_body else "DIFFER",
            "MATCH" if same_ct else "DIFFER(%s/%s)" % (rct, pct),
            "" if same_body else " | ref=%s port=%s" % (rbody[:70].replace("\n", " "), pbody[:70].replace("\n", " ")),
        )
    )
