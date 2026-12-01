import json
import re
import subprocess
import time
import urllib.error
import urllib.request

DB = "nudge_roles_members_live"
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
PORT = 3121
ORIGIN = "http://localhost:%d" % PORT
ARTIFACT = "rust/parity/settings/leaf/nudge-role-members-live.json"

env = dict(
    line.split("=", 1)
    for line in open("/tmp/nudge-roles-members-server.env").read().splitlines()
    if "=" in line
)


def post(path, payload, token=None):
    req = urllib.request.Request(
        ORIGIN + path,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json",
                 **({"authorization": "Bearer " + token} if token else {})},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=60) as resp:
        return json.load(resp)


proc = subprocess.Popen(
    [env["SERVER_BIN"], *env.get("ARGS", "").split()],
    stdout=open("/tmp/roles-members-server.log", "w"),
    stderr=subprocess.STDOUT,
    env={
        "PATH": "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin",
        "HOME": "/Users/tonminh-mac",
        "PG_DATABASE_URL": "postgres://postgres@127.0.0.1:5444/" + DB,
        "REDIS_URL": "redis://127.0.0.1:46501",
        "METADATA_REDIS_URL": "redis://127.0.0.1:46501/15",
        "APP_SECRET": env["APP_SECRET"],
        "NODE_PORT": str(PORT),
        "SERVER_URL": ORIGIN,
        "FRONTEND_URL": ORIGIN,
    },
)


def ready():
    for _ in range(120):
        try:
            with urllib.request.urlopen(ORIGIN + "/healthz", timeout=2):
                return True
        except Exception:
            time.sleep(1)
    return False


ok = ready()
if not ok:
    proc.kill()
    raise SystemExit("server did not boot; see /tmp/roles-members-server.log")

signup = post(
    "/auth/sign-up",
    {
        "email": "roles-lane-%d@nudge.test" % int(time.time()),
        "password": "roles-lane-password",
        "workspaceDisplayName": "Roles Lane",
        "locale": "en",
    },
)
token = signup["accessToken"]

ROLE_Q = "query GetRoles { getRoles { id label isEditable workspaceMembers { id userId userEmail name { firstName lastName } avatarUrl } } }"
MEMBER_Q = "query FindMany { workspaceMembers(first: 20) { edges { node { id userId userEmail name { firstName lastName } avatarUrl position } } totalCount } }"

roles = post("/metadata", {"query": ROLE_Q}, token)["data"]
members = post("/graphql", {"query": MEMBER_Q}, token)["data"]

artifact = {
    "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "database": DB,
    "roleEndpoint": "/metadata",
    "roleQuery": ROLE_Q,
    "memberEndpoint": "/graphql",
    "memberQuery": MEMBER_Q,
    "roles": roles,
    "members": members,
}
json.dump(artifact, open(ARTIFACT, "w"), indent=2)

short = lambda v: v[:8] + "…" if isinstance(v, str) and re.fullmatch(r"[0-9a-f-]{36}", v) else v
role_ids = {m["id"] for r in roles["getRoles"] for m in r.get("workspaceMembers") or []}
root_ids = {e["node"]["id"] for e in members["workspaceMembers"]["edges"]}
print("roles:", len(roles["getRoles"]))
print("role-member ids:", sorted(i[:8] for i in role_ids))
print("root member ids:", sorted(i[:8] for i in root_ids))
print("intersection:", sorted(i[:8] for i in role_ids & root_ids))
for r in roles["getRoles"]:
    print("role", r["label"], "members:", [{k: short(v) for k, v in m.items()} for m in r.get("workspaceMembers") or []])
for e in members["workspaceMembers"]["edges"]:
    print("root member:", {k: short(v) for k, v in e["node"].items()})

proc.terminate()
proc.wait(timeout=10)
