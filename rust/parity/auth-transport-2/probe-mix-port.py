import json
import time
import urllib.error
import urllib.request

BASE = "http://127.0.0.1:3074"
MIX = '{"query":"{ people { totalCount } currentUser { id } }"}'


def post(path, payload, token=None):
    req = urllib.request.Request(f"{BASE}{path}", data=json.dumps(payload).encode(), method="POST")
    req.add_header("content-type", "application/json")
    req.add_header("origin", BASE)
    if token:
        req.add_header("authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf8", "replace")
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {"raw": raw[:300]}


suffix = int(time.time())
email = f"mixprobe-{suffix}@nudge.test"
st, body = post(
    "/auth/sign-up",
    {
        "email": email,
        "password": "SuperSecret123",
        "workspaceDisplayName": "Mix Probe",
        "subdomain": f"mixprobe-{suffix}",
    },
)
token = body.get("accessToken") if isinstance(body, dict) else None
lines = [f"sign_up http={st} token_len={len(token) if token else 0}"]

if token:
    st2, body2 = post("/graphql", {"query": "{ people { totalCount } currentUser { id } }"}, token)
    errs = []
    for err in (body2.get("errors") or []) if isinstance(body2, dict) else []:
        ext = err.get("extensions") or {}
        errs.append(
            {
                "message": err.get("message"),
                "code": ext.get("code"),
                "subCode": ext.get("subCode"),
                "ext_keys": sorted(ext.keys()),
            }
        )
    lines.append(f"port_mix http={st2} errors={json.dumps(errs)}")
    lines.append(f"port_raw={json.dumps(body2)[:300]}")

open("/tmp/mix-port.txt", "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
