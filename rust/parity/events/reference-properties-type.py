import json
import os
import urllib.error
import urllib.request

BASE = os.environ.get("REF_ORIGIN", "http://127.0.0.1:3001")
TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/sub-ref-token.json")
OUT = os.path.join(os.path.dirname(__file__), "reference-properties-type-2026-12-02.json")
FRAG = (
    "fragment T on __Type { kind name ofType { kind name ofType { kind name ofType {"
    " kind name ofType { kind name } } } } }"
)
NAMES = [
    "ObjectRecordEventProperties",
    "MetadataEventAction",
    "ObjectRecordEvent",
    "JobStatus",
    "ObjectRecordEventWithQueryIds",
]


def label(node):
    if not node:
        return "?"
    if node.get("kind") == "NON_NULL":
        return label(node.get("ofType")) + "!"
    if node.get("kind") == "LIST":
        return "[" + label(node.get("ofType")) + "]"
    return node.get("name") or "?"


def main():
    state = json.load(open(TOKEN_FILE))
    token = state.get("accessToken") or state.get("token")
    host = (state.get("origin") or "").split("//", 1)[-1].split("/", 1)[0] or None
    rows = []
    for name in NAMES:
        query = FRAG + ' query { __type(name: "%s") { name kind description enumValues { name }' % name
        query += " inputFields { name } fields { name type { ...T } } } }"
        req = urllib.request.Request(
            BASE + "/metadata", data=json.dumps({"query": query}).encode(), method="POST"
        )
        req.add_header("Content-Type", "application/json")
        req.add_header("Authorization", "Bearer " + token)
        req.add_header("Host", host)
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                body = json.loads(resp.read().decode())
        except Exception as exc:
            body = {"error": repr(exc)}
        info = ((body.get("data") or {}).get("__type")) or {}
        rows.append(
            {
                "queried": name,
                "exists": bool(info),
                "kind": info.get("kind"),
                "enumValues": [v["name"] for v in info.get("enumValues") or []],
                "fields": [
                    "%s: %s" % (f["name"], label(f.get("type"))) for f in info.get("fields") or []
                ],
                "raw": None if info else body,
            }
        )
    text = json.dumps(rows, indent=1)
    if token and token in text:
        print("refusing to write: token in artifact")
        return 2
    with open(OUT, "w") as fh:
        fh.write(text + "\n")
    print(text[:2600])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
