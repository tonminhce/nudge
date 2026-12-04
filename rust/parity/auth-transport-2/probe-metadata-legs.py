import json, urllib.request

MD_BODY = '{"query":"query { objects(paging: { first: 1 }) { totalCount } }"}'
PORT = "http://127.0.0.1:3074"
REF = "http://127.0.0.1:3001"


def post(url, body, token=None):
    req = urllib.request.Request(url, data=body.encode(), method="POST")
    req.add_header("content-type", "application/json")
    if token:
        req.add_header("authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")
    except Exception as e:
        return None, f"{type(e).__name__}: {e}"


def code_present(text):
    return text.count('"code":"UNAUTHENTICATED"')


ref_tok = json.load(open("/tmp/nudge-ref-creds.json")).get("accessToken") or json.load(
    open("/tmp/nudge-ref-creds.json")
).get("token")
port_tok = json.load(open("/tmp/nudge-parity-creds.json")).get("accessToken") or json.load(
    open("/tmp/nudge-parity-creds.json")
).get("token")

out = []
for label, base, tok in (("REF", REF, ref_tok), ("PORT", PORT, port_tok)):
    st, body = post(f"{base}/metadata", MD_BODY)
    out.append(f"{label} unauth status={st} code_leg={code_present(body)} len={len(body)}")
    keys = []
    try:
        j = json.loads(body)
        for err in j.get("errors") or []:
            keys.append(
                {
                    "message": err.get("message"),
                    "ext_keys": sorted((err.get("extensions") or {}).keys()),
                    "code": (err.get("extensions") or {}).get("code"),
                    "subCode": (err.get("extensions") or {}).get("subCode"),
                }
            )
    except Exception as e:
        keys.append(f"not-json {type(e).__name__}")
    out.append(f"{label} errors={json.dumps(keys)}")

    q = '{"query":"query { objects(paging: { first: 100 }) { edges { node { id nameSingular } } totalCount } }"}'
    st2, body2 = post(f"{base}/metadata", q, tok)
    names = []
    try:
        j2 = json.loads(body2)
        edges = (j2.get("data") or {}).get("objects", {}).get("edges", [])
        names = [e.get("node", {}).get("nameSingular") for e in edges]
        total = (j2.get("data") or {}).get("objects", {}).get("totalCount")
    except Exception as e:
        names = [f"parse-fail {type(e).__name__}: {body2[:120]}"]
        total = None
    out.append(
        f"{label} objects status={st2} edges={len(names)} total={total} person_hits={body2.count(chr(34)+'person'+chr(34))}"
    )
    out.append(f"{label} names={json.dumps(names[:60])}")

open("/tmp/md-leg-probe.txt", "w").write("\n".join(out) + "\n")
print("\n".join(out))
