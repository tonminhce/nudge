import json, urllib.request, urllib.error

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3071"

Q = "query { currentUser { id } }"
GETS = ["/rest/objects", "/rest/people", "/api/objects", "/auth/metadata", "/graphql?ws=1"]


def raw(origin, method, path, body=None, headers=None):
    req = urllib.request.Request(origin + path,
                                 data=json.dumps(body).encode() if body is not None else None,
                                 headers={"content-type": "application/json", **(headers or {})},
                                 method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return {"http": r.status, "body": r.read().decode("utf-8", "replace")[:400]}
    except urllib.error.HTTPError as e:
        return {"http": e.code, "body": e.read().decode("utf-8", "replace")[:400]}
    except Exception as e:
        return {"error": "%s: %s" % (type(e).__name__, str(e)[:120])}


out = {}
for origin, tag in ((REF, "reference"), (PORT, "port")):
    rows = []
    for plane in ("/metadata", "/graphql"):
        for label, headers in (("no-token", {}), ("garbage", {"authorization": "Bearer nope.nope.nope"})):
            r = raw(origin, "POST", plane, {"query": Q}, headers)
            r.update({"plane": plane, "case": label})
            rows.append(r)
            print("%-9s %-10s %-9s http=%s %s" % (tag, plane, label, r.get("http"),
                                                  (r.get("body") or r.get("error"))[:230]))
    for path in GETS:
        r = raw(origin, "GET", path)
        r.update({"plane": path, "case": "no-token-get"})
        rows.append(r)
        print("%-9s %-16s http=%s %s" % (tag, path, r.get("http"),
                                         (r.get("body") or r.get("error"))[:160]))
    out[tag] = rows
    print()

json.dump(out, open("/tmp/ref-guarded-shapes.json", "w"), indent=1)
