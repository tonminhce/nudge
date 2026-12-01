import json
import subprocess
import sys

CRED = "/tmp/nudge-ref-creds.json"
OUT = "/tmp/nudge-kanban-ref-token.json"


def gql(query, access=None):
    creds = json.load(open(CRED))
    headers = ["-H", "content-type: application/json", "-H", "origin: " + creds["origin"]]
    if access:
        headers += ["-H", "authorization: Bearer " + access]
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "40", creds["origin"] + "/metadata",
         *headers, "-d", json.dumps({"query": query})],
        capture_output=True, text=True, check=True,
    )
    body = json.loads(proc.stdout)
    if body.get("errors"):
        raise SystemExit("graphql error: " + json.dumps(body["errors"])[:400])
    return creds, body["data"]


def mint():
    _, signed = gql(
        "mutation { signIn(email: %s, password: %s) "
        "{ availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(json.load(open(CRED))["email"]),
           json.dumps(json.load(open(CRED))["password"]))
    )
    workspaces = signed["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
    workspace = next(
        (w for w in workspaces if w["id"] == json.load(open(CRED))["workspaceId"]),
        workspaces[0],
    )
    _, scoped = gql(
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (workspace["loginToken"], json.load(open(CRED))["origin"])
    )
    access = scoped["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"]["token"]
    json.dump({"accessToken": access, "workspaceId": workspace["id"],
               "origin": json.load(open(CRED))["origin"]}, open(OUT, "w"))
    return access


def access():
    if "--refresh" in sys.argv:
        return mint()
    try:
        return json.load(open(OUT))["accessToken"]
    except Exception:
        return mint()


def main():
    active = access()
    _, views = gql("{ getViews { id name type icon objectMetadataId } }", active)
    counts = {}
    for view in views["getViews"]:
        counts[view["type"]] = counts.get(view["type"], 0) + 1
    print("views by type:", dict(sorted(counts.items())))
    kanban = [v for v in views["getViews"] if v["type"] == "KANBAN"]
    for view in sorted(kanban, key=lambda v: str(v["name"])):
        _, grouped = gql(
            '{ getView(id: "%s") { id name position } }' % view["id"], active
        )
        print("  KANBAN", json.dumps(grouped.get("getView"))[:200],
              "| objectMetadataId=", view["objectMetadataId"])
    if not kanban:
        print("NO_KANBAN_VIEW")


main()
