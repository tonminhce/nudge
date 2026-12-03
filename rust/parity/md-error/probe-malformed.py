import json
import sys
import urllib.request

base = "http://127.0.0.1:3001/metadata"
host = "ws-17jjf9u2nw14bq0hhww4f1e2i8.localhost"
creds = json.load(open(sys.argv[1]))
token = creds.get("accessToken") or creds["token"]
host = creds.get("origin", "").replace("http://", "").replace("https://", "")

QUERIES = [
    ("malformed-id", 'query{ getPageLayoutWidget(id:"not-a-uuid"){ id } }'),
    ("short-id", 'query{ getPageLayoutWidget(id:"abc"){ id } }'),
    ("nil-id", 'query{ getPageLayoutWidget(id:"00000000-0000-4000-8000-000000000001"){ id } }'),
    ("bare-id", 'query{ getPageLayoutWidget{ id } }'),
    ("malformed-layout", 'query{ getPageLayout(id:"not-a-uuid"){ id } }'),
    ("malformed-tab", 'query{ getPageLayoutTab(id:"not-a-uuid"){ id } }'),
]


def envelope(status, body):
    errors = body.get("errors") or []
    first = errors[0] if errors else {}
    ext = first.get("extensions") or {}
    friendly = ext.get("userFriendlyMessage")
    return {
        "http": status,
        "code": ext.get("code"),
        "subCode": ext.get("subCode"),
        "message": first.get("message") or "",
        "extensionKeys": sorted(ext.keys()),
        "userFriendlyMessage": friendly.get("message") if isinstance(friendly, dict) else friendly,
        "hasData": bool(body.get("data")),
        "keys": sorted(body.keys()),
    }


out = {}
for label, query in QUERIES:
    payload = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        base,
        data=payload,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer %s" % token,
            "host": host,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as res:
            out[label] = envelope(res.status, json.loads(res.read().decode()))
    except urllib.error.HTTPError as error:
        out[label] = envelope(error.code, json.loads(error.read().decode()))

with open("rust/parity/md-error/reference-malformed-id.json", "w") as fh:
    json.dump(out, fh, indent=1, sort_keys=True)

with open("rust/parity/md-error/_malformed.txt", "w") as fh:
    for label in sorted(out):
        row = out[label]
        fh.write(
            "%-20s http=%s code=%s sub=%s keys=%s hasData=%s\n%22smsg=%s | friendly=%s\n"
            % (
                label,
                row["http"],
                row["code"],
                row["subCode"],
                ",".join(row["extensionKeys"]),
                row["hasData"],
                "",
                row["message"],
                row["userFriendlyMessage"],
            )
        )
print("PROBES_DONE")
