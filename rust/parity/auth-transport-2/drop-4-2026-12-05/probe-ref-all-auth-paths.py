import json
import urllib.request

REF = "http://127.0.0.1:3001"

# No anonymous POST is sent to a credential-free path (sign-up, tokens, token, client-metadata): if a
# route were live there, the request could reach a handler and write. Those paths get a GET leg only,
# which the reference router refuses before any handler. Every POST below names an auth-guarded path,
# so the credential check runs first and no row can be written.
LEGS = [
    ("GET", "/auth/sign-up"),
    ("GET", "/auth/tokens"),
    ("GET", "/auth/token"),
    ("GET", "/auth/apps/client-metadata.json"),
    ("GET", "/auth/workspace-invitations"),
    ("POST", "/auth/workspace-invitations/accept"),
    ("POST", "/auth/workspace-invitations/resend"),
    ("POST", "/auth/workspace-invitations/delete"),
    ("GET", "/auth/otp/provision"),
    ("POST", "/auth/otp/provision"),
    ("POST", "/auth/otp/provision-user"),
    ("POST", "/auth/otp/verify"),
    ("POST", "/auth/otp/tokens"),
    ("POST", "/auth/otp/recovery/tokens"),
    ("POST", "/auth/otp/backup-codes"),
    ("GET", "/auth/otp/backup-codes/status"),
    ("POST", "/auth/otp/method/delete"),
    ("POST", "/auth/otp/recovery/generate"),
    ("POST", "/auth/sso/exchange-token"),
    ("POST", "/auth/workspace"),
    ("POST", "/auth/workspace/activate"),
    ("POST", "/auth/impersonate"),
    ("POST", "/auth/impersonation/tokens"),
    ("POST", "/auth/stop-impersonation"),
    ("GET", "/auth/me"),
    ("GET", "/auth/roles"),
]

print("=== REFERENCE %s: the answer for every path the port registers on its REST auth plane ===" % REF)
print("=== anonymous, read-only; no body that could be accepted by a handler ===\n")

for method, path in LEGS:
    req = urllib.request.Request(REF + path, method=method)
    data = None
    if method == "POST":
        data = b"{}"
        req.add_header("content-type", "application/json")
    try:
        with urllib.request.urlopen(req, data=data, timeout=20) as res:
            status = res.status
            raw = res.read().decode("utf-8", "replace")
            ctype = res.headers.get("content-type", "")
    except urllib.error.HTTPError as exc:
        status = exc.code
        raw = exc.read().decode("utf-8", "replace")
        ctype = exc.headers.get("content-type", "")
    except Exception as exc:  # noqa: BLE001
        print("%-5s %-38s ERROR %s" % (method, path, exc))
        continue
    body = raw[:160].replace("\n", " ")
    if not raw.strip().startswith("{"):
        body = "<non-json %d bytes, starts %r>" % (len(raw), raw[:40])
    print("%-5s %-38s http=%-3s ct=%-32s body=%s" % (method, path, status, ctype, body))
