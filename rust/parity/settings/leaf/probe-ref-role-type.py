import json
import re
import subprocess

creds = json.load(open("/tmp/nudge-roles-members-ref-token.json"))
origin = creds["origin"].rstrip("/")


def gql(path, query):
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "40", origin + path,
         "-H", "content-type: application/json", "-H", "origin: " + origin,
         "-H", "authorization: Bearer " + creds["accessToken"],
         "-d", json.dumps({"query": query})],
        capture_output=True, text=True, check=True,
    )
    try:
        return json.loads(proc.stdout)
    except Exception:
        return {"raw": proc.stdout[:300]}


out = {}
out["role_on_metadata"] = gql(
    "/metadata",
    '{ __type(name: "Role") { name fields { name type { kind name ofType { kind name } } } } }',
)
out["role_on_graphql"] = gql(
    "/graphql",
    '{ __type(name: "Role") { name fields { name type { kind name ofType { kind name } } } } }',
)
out["ws_member_type_graphql"] = gql(
    "/graphql",
    '{ __type(name: "WorkspaceMember") { name fields { name type { kind name ofType { kind name ofType { kind name } } } } } }',
)
for k, v in out.items():
    t = (v.get("data") or {}).get("__type")
    if not t:
        print(k, "->", json.dumps(v)[:200])
        continue
    print(k, "type:", t["name"])
    for f in t["fields"]:
        ty = f["type"]
        name = ty.get("name") or (ty.get("ofType") or {}).get("name") or json.dumps(ty)
        print("   ", f["name"], "->", name)
