import json
import subprocess
import sys
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
TOKEN_FILE = "/tmp/mc-roots-extra-token.json"
ROOTS = sys.argv[1].split(",")

DEPTH = 4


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


subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
data = json.load(open(TOKEN_FILE))
origin = data["origin"].split("://", 1)[1]

TYPES = "kind name ofType {" * (DEPTH - 1) + "kind name" + "}" * (DEPTH - 1)
DOC = (
    "{ __type(name: \"%s\") { fields(includeDeprecated: true) { name args { name defaultValue "
    "type { %s } } type { %s } } } }"
) % ("%s", TYPES, TYPES)

for plane in ("/graphql", "/metadata"):
    for parent in ("Query", "Mutation"):
        req = urllib.request.Request(
            "http://127.0.0.1:3001" + plane,
            data=json.dumps({"query": DOC % parent}).encode(),
            method="POST",
        )
        req.add_header("Content-Type", "application/json")
        req.add_header("Authorization", "Bearer " + data["token"])
        req.add_header("Host", origin)
        try:
            with urllib.request.urlopen(req, timeout=40) as resp:
                answer = json.loads(resp.read().decode())
        except Exception as error:
            print("%s %s: transport error %s" % (plane, parent, error))
            continue
        fields = (((answer.get("data") or {}).get("__type") or {})).get("fields")
        if fields is None:
            print("%s %s: no fields (%s)" % (plane, parent, json.dumps(answer.get("errors"))[:200]))
            continue
        by_name = {f["name"]: f for f in fields}
        for root in ROOTS:
            f = by_name.get(root)
            if not f:
                continue
            args = ", ".join(
                "%s: %s%s"
                % (
                    a["name"],
                    render(a["type"]),
                    "" if a.get("defaultValue") is None else " = " + str(a["defaultValue"]),
                )
                for a in (f.get("args") or [])
            )
            print("%s %s %s(%s) -> %s" % (plane, parent, root, args, render(f["type"])))
        if plane == "/metadata":
            missing = [r for r in ROOTS if r not in by_name]
            if missing:
                print("%s %s: ABSENT %s" % (plane, parent, " ".join(missing)))
