import json
import re
import subprocess
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
PDIR = WT + "/rust/parity/auth-roots-2026-12-04"
TOKEN_FILE = "/tmp/mc-ref-census-token.json"

AUTHISH = re.compile(
    r"token|auth|sign|api.?key|otp|two.?factor|password|email|workspace|impersonat|"
    r"invit|session|member|mfa|credential|sso|register|logout|renew|verif",
    re.IGNORECASE,
)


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


def introspect(plane, document, origin, token):
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + plane,
        data=json.dumps({"query": document}).encode(),
        method="POST",
    )
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    req.add_header("Host", origin)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.loads(resp.read().decode())
    except Exception as error:  # noqa: BLE001 - the census records the failure inline
        return {"transportError": str(error)}


subprocess.run(
    ["python3", WT + "/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", TOKEN_FILE],
    check=True,
    capture_output=True,
)
data = json.load(open(TOKEN_FILE))
origin = data["origin"].split("://", 1)[1]
token = data["token"]

DOC = (
    '{ __type(name: "%s") { fields(includeDeprecated: true) { name args { name defaultValue '
    "type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } "
    "type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }"
)

for plane, out in (("/metadata", "reference-metadata-all-roots.txt"), ("/graphql", "reference-core-all-roots.txt")):
    lines = []
    for parent in ("Query", "Mutation", "Subscription"):
        answer = introspect(plane, DOC % parent, origin, token)
        fields = ((answer.get("data") or {}).get("__type") or {}).get("fields")
        if fields is None:
            lines.append("%s: no fields (%s)" % (parent, json.dumps(answer)[:200]))
            continue
        for field in sorted(fields, key=lambda f: f["name"]):
            args = ", ".join(
                "%s: %s%s"
                % (
                    a["name"],
                    render(a["type"]),
                    "" if a.get("defaultValue") is None else " = " + str(a["defaultValue"]),
                )
                for a in (field.get("args") or [])
            )
            lines.append(
                "%s %s(%s) -> %s%s"
                % (parent, field["name"], args, render(field["type"]), "" if AUTHISH.search(field["name"]) else "  [not-authish]")
            )
    open(PDIR + "/" + out, "w").write("\n".join(lines) + "\n")
    authish = [line for line in lines if "  [not-authish]" not in line]
    print("PLANE=%s TOTAL=%d AUTHISH=%d FILE=%s" % (plane, len(lines), len(authish), out))
