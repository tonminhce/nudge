import json
import re
import subprocess
import time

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
    body = json.loads(proc.stdout)
    if body.get("errors"):
        raise SystemExit("graphql error: " + json.dumps(body["errors"])[:400])
    return body["data"]


ROLE_Q = "query GetRoles { getRoles { id label isEditable workspaceMembers { id userId userEmail name { firstName lastName } avatarUrl } } }"
MEMBER_Q = "query FindMany { workspaceMembers(first: 20) { edges { node { id userId userEmail name { firstName lastName } avatarUrl position } } totalCount } }"

roles = gql("/metadata", ROLE_Q)
members = gql("/graphql", MEMBER_Q)

artifact = {
    "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "roleEndpoint": "/metadata",
    "roleQuery": ROLE_Q,
    "memberEndpoint": "/graphql",
    "memberQuery": MEMBER_Q,
    "roles": roles,
    "members": members,
}
with open("rust/parity/settings/leaf/reference-role-members-live.json", "w") as fh:
    json.dump(artifact, fh, indent=2)


def short(v):
    return v[:8] + "…" if isinstance(v, str) and re.fullmatch(r"[0-9a-f-]{36}", v) else v


role_member_ids = {m["id"] for r in roles["getRoles"] for m in r.get("workspaceMembers") or []}
root_ids = {e["node"]["id"] for e in members["workspaceMembers"]["edges"]}
print("roles:", len(roles["getRoles"]))
print("role-member ids:", sorted(i[:8] for i in role_member_ids))
print("root member ids:", sorted(i[:8] for i in root_ids))
print("intersection:", sorted(i[:8] for i in role_member_ids & root_ids))
for r in roles["getRoles"]:
    print("role", r["label"], "members:", [{k: short(v) for k, v in m.items()} for m in r.get("workspaceMembers") or []])
for e in members["workspaceMembers"]["edges"]:
    print("root member:", {k: short(v) for k, v in e["node"].items()})
