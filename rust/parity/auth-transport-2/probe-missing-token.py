import json, urllib.request, urllib.error

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3071"

CASES = [
    ("GET", "/auth/me", None),
    ("GET", "/auth/me", "garbage-token-abc"),
    ("GET", "/auth/status", None),
    ("GET", "/auth/providers", None),
    ("GET", "/api/auth/me", None),
    ("POST", "/auth/me", None),
]


def probe(origin, method, path, token):
    headers = {}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(origin + path, data=b"{}" if method == "POST" else None,
                                 headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            body = r.read().decode("utf-8", "replace")
            return {"http": r.status, "ctype": r.headers.get("content-type"),
                    "body": body[:700], "headers": {k.lower(): v for k, v in r.headers.items()
                                                    if k.lower() in ("www-authenticate", "set-cookie")}}
    except urllib.error.HTTPError as e:
        body = e.read().decode("utf-8", "replace")
        return {"http": e.code, "ctype": e.headers.get("content-type"),
                "body": body[:700], "headers": {k.lower(): v for k, v in e.headers.items()
                                                if k.lower() in ("www-authenticate", "set-cookie")}}
    except Exception as e:
        return {"error": "%s: %s" % (type(e).__name__, str(e)[:120])}


out = []
for method, path, token in CASES:
    row = {"method": method, "path": path, "token": "garbage" if token else "none"}
    row["reference"] = probe(REF, method, path, token)
    row["port"] = probe(PORT, method, path, token)
    out.append(row)
    r = row["reference"]
    p = row["port"]
    print("%-5s %-16s token=%-7s REF http=%s hdr=%s body=%s" % (
        method, path, row["token"], r.get("http"), json.dumps(r.get("headers")),
        (r.get("body") or r.get("error"))[:220]))
    print("%-5s %-16s token=%-7s PORT http=%s body=%s" % (
        "", "", "", p.get("http"), (p.get("body") or p.get("error"))[:220]))
    print()

open("/tmp/ref-missing-token.json", "w").write(json.dumps(out, indent=1))
