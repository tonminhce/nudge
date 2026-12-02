import json
import os
import subprocess
import sys

REF_CRED = os.environ.get("STUB_REF_CRED", "/tmp/nudge-ref-creds.json")
REF_OUT = os.environ.get("STUB_REF_TOKEN", "/tmp/nudge-stub-ref-token.json")
PORT_CRED = os.environ.get("STUB_PORT_CRED", "/tmp/followups-port-creds.json")
PORT_OUT = os.environ.get("STUB_PORT_TOKEN", "/tmp/nudge-stub-port-token.json")


def gql(base, query, token=None, origin=None, plane="/metadata"):
    headers = ["-H", "content-type: application/json"]
    if origin:
        headers += ["-H", "origin: " + origin]
    if token:
        headers += ["-H", "authorization: Bearer " + token]
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "45", base.rstrip("/") + plane, *headers,
         "-d", json.dumps({"query": query})],
        capture_output=True, text=True,
    )
    if proc.returncode != 0:
        raise SystemExit("curl failed: " + proc.stderr[:200])
    body = json.loads(proc.stdout) if proc.stdout.strip() else {}
    if body.get("errors"):
        raise SystemExit(plane + " graphql error: " + json.dumps(body["errors"])[:300])
    if "data" not in body:
        raise SystemExit(plane + " no data: " + proc.stdout[:300])
    return body["data"]


def gql_any(base, query, token=None, origin=None):
    last = None
    for plane in ("/metadata", "/graphql"):
        try:
            return gql(base, query, token, origin, plane)
        except SystemExit as error:
            last = error
    raise last


def mint_ref():
    creds = json.load(open(REF_CRED))
    origin = creds["origin"]
    data = gql(
        origin,
        "mutation { signIn(email: %s, password: %s) { availableWorkspaces { "
        "availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        origin=origin,
    )
    candidates = data["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
    workspace = next((w for w in candidates if w["id"] == creds.get("workspaceId")), candidates[0])
    scoped = gql(
        origin,
        "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) { "
        "tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (json.dumps(workspace["loginToken"]), json.dumps(origin)),
        origin=origin,
    )
    token = scoped["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
    json.dump({"origin": origin, "token": token, "workspaceId": workspace["id"]},
              open(REF_OUT, "w"))
    print("reference token minted for", origin, "workspace", workspace["id"])


def mint_port():
    creds = json.load(open(PORT_CRED))
    origin = os.environ.get("STUB_PORT_ORIGIN") or creds["origin"]
    data = gql_any(
        origin,
        "mutation { signIn(email: %s, password: %s) { availableWorkspaces { "
        "availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
        origin=origin,
    )
    candidates = data["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
    workspace = next((w for w in candidates if w["id"] == creds.get("workspaceId")), candidates[0])
    scoped = gql_any(
        origin,
        "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) { "
        "tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (json.dumps(workspace["loginToken"]), json.dumps(origin)),
    )
    token = scoped["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
    json.dump({"origin": origin, "token": token, "workspaceId": workspace["id"]},
              open(PORT_OUT, "w"))
    print("port token minted for", origin, "workspace", workspace["id"])


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "both"
    if which in ("both", "ref"):
        mint_ref()
    if which in ("both", "port"):
        mint_port()
