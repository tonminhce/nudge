import json
import subprocess
import sys
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
PDIR = WT + "/rust/parity/auth-roots-2026-12-04"
TOKEN_FILE = "/tmp/mc-ref-introspect-token.json"

TYPES = sys.argv[1].split(",")
WRAP = "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"

subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
data = json.load(open(TOKEN_FILE))
origin = data["origin"].split("://", 1)[1]


def render(node):
    if not node:
        return "?"
    kind = node.get("kind")
    inner = node.get("ofType")
    if kind == "NON_NULL":
        return render(inner) + "!"
    if kind == "LIST":
        return "[" + render(inner) + "]"
    return node.get("name") or kind or "?"


def post(plane, document):
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + plane,
        data=json.dumps({"query": document}).encode(),
        method="POST",
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + data["token"])
    req.add_header("Host", origin)
    with urllib.request.urlopen(req, timeout=40) as resp:
        return json.loads(resp.read().decode())


out = []
for name in TYPES:
    if not name:
        continue
    document = (
        "{ __type(name: \"%s\") { name kind inputFields { name type { %s } } "
        "fields(includeDeprecated: true) { name type { %s } } possibleTypes { name } } }"
    ) % (name, WRAP, WRAP)
    answer = post("/metadata", document)
    node = (answer.get("data") or {}).get("__type")
    if node is None:
        out.append("TYPE %s: absent (%s)" % (name, json.dumps(answer.get("errors"))[:160]))
        continue
    out.append("TYPE %s kind=%s" % (name, node.get("kind")))
    for field in node.get("inputFields") or []:
        out.append("  input %s: %s" % (field["name"], render(field["type"])))
    for field in node.get("fields") or []:
        out.append("  field %s: %s" % (field["name"], render(field["type"])))
    for member in node.get("possibleTypes") or []:
        out.append("  member %s" % member["name"])

open(PDIR + "/reference-root-shapes-invitations.txt", "w").write("\n".join(out) + "\n")
print("\n".join(out))
