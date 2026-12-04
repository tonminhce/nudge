import json
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3074"
QUERY = '{"query":"{ people { totalCount } currentUser { id } }"}'


def token(path):
    d = json.load(open(path))
    return d.get("accessToken") or d.get("token")


def gql(base, tok):
    req = urllib.request.Request(f"{base}/graphql", data=QUERY.encode(), method="POST")
    req.add_header("content-type", "application/json")
    req.add_header("authorization", f"Bearer {tok}")
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")
    except Exception as e:
        return None, f"{type(e).__name__}: {e}"


out = []
for label, base, creds in (("REF", REF, "/tmp/nudge-ref-creds.json"), ("PORT", PORT, "/tmp/nudge-parity-creds.json")):
    st, body = gql(base, token(creds))
    keys = []
    try:
        j = json.loads(body)
        for err in j.get("errors") or []:
            ext = err.get("extensions") or {}
            keys.append(
                {
                    "message": err.get("message"),
                    "code": ext.get("code"),
                    "subCode": ext.get("subCode"),
                    "ext_keys": sorted(ext.keys()),
                }
            )
        data_keys = sorted((j.get("data") or {}).keys())
    except Exception:
        keys = [{"raw": body[:200]}]
        data_keys = []
    out.append(f"{label} http={st} data={data_keys} errors={json.dumps(keys)[:600]}")

open("/tmp/mix-probe.txt", "w").write("\n".join(out) + "\n")
print("\n".join(out))
