import json
import subprocess
import sys
import time

CRED = "/tmp/nudge-ref-creds.json"
OUT = "/tmp/nudge-kanban-ref-token.json"


def endpoint(creds):
    return (creds.get("origin") or "http://127.0.0.1:3001").rstrip("/") + "/metadata"


def gql(creds, query, token=None):
    headers = ["-H", "content-type: application/json",
               "-H", "origin: " + creds["origin"]]
    if token:
        headers += ["-H", "authorization: Bearer " + token]
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "40", endpoint(creds), *headers,
         "-d", json.dumps({"query": query})],
        capture_output=True, text=True, check=True,
    )
    body = json.loads(proc.stdout)
    if body.get("errors"):
        raise SystemExit("graphql error: " + json.dumps(body["errors"])[:400])
    return body["data"]


creds = json.load(open(CRED))
data = gql(
    creds,
    "mutation { signIn(email: %s, password: %s) { "
    "availableWorkspaces { availableWorkspacesForSignIn { "
    "id loginToken workspaceUrls { subdomainUrl } } } } }"
    % (json.dumps(creds["email"]), json.dumps(creds["password"])),
)
workspace = next(
    (w for w in data["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
     if w["id"] == creds["workspaceId"]),
    data["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0],
)
scoped = gql(
    creds,
    "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) "
    "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
    % (json.dumps(workspace["loginToken"]), json.dumps(creds["origin"])),
)
access = scoped["getAuthTokensFromLoginToken"]["tokens"][
    "accessOrWorkspaceAgnosticToken"]["token"]
views = gql(
    creds,
    "{ getViews(viewTypes: [KANBAN]) { nodes { "
    "id name icon viewType objectMetadataName } } }",
    access,
)["getViews"]["nodes"]
payload = {
    "accessToken": access,
    "workspaceId": creds["workspaceId"],
    "origin": creds["origin"],
    "mintedAt": int(time.time()),
}
json.dump(payload, open(OUT, "w"))
print("MINT_OK kanban_views=%d" % len(views))
for node in views:
    print("  %s | %s | object=%s | icon=%s"
          % (node["id"], node["name"], node["objectMetadataName"], node["icon"]))
