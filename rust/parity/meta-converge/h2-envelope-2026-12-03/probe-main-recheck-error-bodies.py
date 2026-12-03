import json, subprocess, urllib.request, urllib.error, uuid

subprocess.run(["/usr/bin/python3", "/tmp/ref-login.py"], capture_output=True)
c = json.load(open("/tmp/ref-token-creds.json"))
tok, origin = c["token"], c["origin"]
host = origin.split("//", 1)[1].split(":3001")[0]

def gq(query, variables):
    body = json.dumps({"query": query, "variables": variables}).encode()
    req = urllib.request.Request(
        "http://127.0.0.1:3001/metadata",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Host": host + ":3001",
            "Authorization": "Bearer " + tok,
            "Origin": origin,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, json.load(r)
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", "replace")
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, raw[:900]

rnd = str(uuid.uuid4())
out = {"randomId": rnd, "measuredAt": "2026-12-03", "cases": []}

for root in ("getPageLayout", "getPageLayoutTab", "getPageLayoutWidget", "getView"):
    shapes = [
        ("var", "query($id: UUID!) { %s(id: $id) { id } }" % root, {"id": rnd}),
        ("inline", 'query { %s(id: "%s") { id } }' % (root, rnd), {}),
        ("alias", "query($id: UUID!) { aliased: %s(id: $id) { id } }" % root, {"id": rnd}),
    ]
    if root == "getPageLayout":
        shapes.append(
            (
                "two-root",
                "query($id: UUID!) { a: getPageLayout(id: $id) { id } b: getView(id: $id) { id } }",
                {"id": rnd},
            )
        )
    for label, q, vars_ in shapes:
        st, js = gq(q, vars_)
        out["cases"].append(
            {
                "root": root,
                "shape": label,
                "query": q.replace(rnd, "<uuid>"),
                "status": st,
                "hasDataKey": ("data" in js) if isinstance(js, dict) else None,
                "data": js.get("data") if isinstance(js, dict) else None,
                "errors": js.get("errors") if isinstance(js, dict) else js,
            }
        )

json.dump(out, open("/tmp/bR-refprobe.json", "w"), indent=1)
for case in out["cases"]:
    errs = case["errors"]
    print(
        "%-20s %-9s http=%s data=%s err=%s"
        % (
            case["root"],
            case["shape"],
            case["status"],
            json.dumps(case["data"]),
            [
                ((e.get("message") or "")[:40], (e.get("extensions") or {}).get("code"))
                for e in errs
            ]
            if isinstance(errs, list)
            else str(errs)[:70],
        )
    )
