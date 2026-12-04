import json, urllib.request, urllib.error, re, sys

creds = json.load(open("/tmp/ref-token-creds.json"))
origin = creds["origin"]
token = creds["token"]
host = origin.split("://", 1)[1]
if ".localhost" in host:
    tail = host.split(".localhost", 1)[1]
    api = "http://127.0.0.1" + tail
else:
    api, host = origin, None

ROWS = [
    ("/auth/check-user", ["post"]),
    ("/auth/sign-up", ["post"]),
    ("/auth/login-token", ["post"]),
    ("/auth/tokens", ["post"]),
    ("/auth/token", ["post"]),
    ("/auth/sign-out", ["post"]),
    ("/auth/me", ["get"]),
    ("/auth/roles", ["get"]),
    ("/auth/api-keys", ["post"]),
    ("/auth/api-keys/token", ["post"]),
    ("/auth/api-keys/revoke", ["post"]),
    ("/auth/verify-email", ["post"]),
    ("/auth/resend-email-verification-token", ["post"]),
    ("/auth/email-password-reset-link", ["post"]),
    ("/auth/validate-password-reset-token", ["post"]),
    ("/auth/update-password-via-reset-token", ["post"]),
    ("/auth/workspace-invitations", ["post", "get"]),
    ("/auth/workspace-invitations/resend", ["post"]),
    ("/auth/workspace-invitations/delete", ["post"]),
    ("/auth/workspace-invitations/accept", ["post"]),
    ("/auth/workspace-invite-hash-valid", ["post"]),
    ("/auth/workspace-from-invite-hash", ["post"]),
    ("/auth/otp/provision", ["post"]),
    ("/auth/otp/provision-user", ["post"]),
    ("/auth/otp/verify", ["post"]),
    ("/auth/otp/tokens", ["post"]),
    ("/auth/otp/recovery/tokens", ["post"]),
    ("/auth/otp/backup-codes", ["post"]),
    ("/auth/otp/backup-codes/status", ["get"]),
    ("/auth/otp/method/delete", ["post"]),
    ("/auth/otp/recovery/generate", ["post"]),
    ("/auth/workspace", ["post"]),
    ("/auth/workspace/activate", ["post"]),
    ("/auth/impersonate", ["post"]),
    ("/auth/impersonation/tokens", ["post"]),
    ("/auth/stop-impersonation", ["post"]),
    ("/auth/sso/exchange-token", ["post"]),
]


def request(url, method, body=None, headers=None):
    all_headers = dict(headers or {})
    if host:
        all_headers["Host"] = host
    data = json.dumps(body).encode() if body is not None else None
    if data is not None:
        all_headers.setdefault("Content-Type", "application/json")
    req = urllib.request.Request(url, data=data, headers=all_headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=45) as resp:
            return resp.status, resp.read()[:400].decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read()[:400].decode("utf-8", "replace")
    except Exception as exc:
        return 0, str(exc)[:200]


def cannot_route(status, body):
    if status != 404:
        return False
    flat = (body or "").replace(" ", "")
    return '"Cannot' in flat or '"NotFound"' in flat


out = {}
for path, methods in ROWS:
    per = {}
    for m in methods:
        st, bd = request(api + path, m.upper(), None if m == "get" else {})
        per[m] = {"http": st, "cannotRoute": cannot_route(st, bd),
                  "head": re.sub(r"\s+", " ", bd)[:120]}
    out[path] = per

for plane in ("metadata", "graphql"):
    q = "{ __schema { queryType { fields { name } } mutationType { fields { name } } } }"
    st, bd = request(api + "/" + plane, "POST", {"query": q},
                     {"authorization": "Bearer " + token})
    names = []
    try:
        data = json.loads(bd)
        sch = data.get("data", {}).get("__schema") or {}
        names = [f["name"] for f in (sch.get("queryType") or {}).get("fields", [])]
        names += [f["name"] for f in (sch.get("mutationType") or {}).get("fields", [])]
    except Exception:
        names = []
    auth = sorted(n for n in names if re.search(
        r"sign|auth|token|otp|invite|workspace|password|email|apiKey|api|role|currentUser|impersonat|recovery|backup|checkUser",
        n, re.I))
    out["introspection:" + plane] = {"http": st, "fieldCount": len(names), "authNames": auth}

json.dump(out, open("/tmp/auth-ref-probe.json", "w"), indent=1)
for k, v in out.items():
    if k.startswith("introspection"):
        print(k, "http", v["http"], "fields", v["fieldCount"])
        print("   ", ", ".join(v["authNames"])[:1500])
    else:
        print(k, " ".join("%s:%s%s" % (m, d["http"], "/cannot-route" if d["cannotRoute"] else "")
                          for m, d in v.items()))
