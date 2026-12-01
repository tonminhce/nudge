import json
import sys
import urllib.request

CREDS = "/tmp/nudge-ref-creds.json"
REF_SCHEMA = "/tmp/ref-schema.json"


def _host(url):
    return url.split("://", 1)[1].split("/", 1)[0].split(":", 1)[0]


def gql(query, variables=None):
    creds = json.load(open(CREDS))
    origin = creds["origin"]
    host = _host(origin)
    target = origin.replace(host, "127.0.0.1") + "/metadata"
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    req = urllib.request.Request(
        target,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Host": host,
            "Authorization": "Bearer " + creds["accessToken"],
        },
    )
    with urllib.request.urlopen(req, timeout=90) as resp:
        return json.load(resp)


def refresh_creds():
    creds = json.load(open(CREDS))
    origin = creds["origin"]
    host = _host(origin)
    base = origin.replace(host, "127.0.0.1")
    def call(query):
        req = urllib.request.Request(
            base + "/metadata",
            data=json.dumps({"query": query}).encode(),
            headers={"Content-Type": "application/json", "Host": host},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.load(resp)

    sign_in = call(
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"])
    )
    if not sign_in.get("data"):
        raise SystemExit("signIn failed: " + json.dumps(sign_in)[:240])
    entry = sign_in["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]
    exchanged = call(
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (entry["loginToken"], origin)
    )
    if not exchanged.get("data"):
        raise SystemExit("exchange failed: " + json.dumps(exchanged)[:240])
    creds["accessToken"] = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]
    creds["workspaceId"] = entry["id"]
    with open(CREDS, "w") as handle:
        json.dump(creds, handle)
    print("refreshed:", len(creds["accessToken"]), "chars workspace", entry["id"])


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--refresh":
        refresh_creds()
        return
    raw = sys.stdin.read().strip() if not sys.stdin.isatty() else ""
    if raw:
        print(json.dumps(gql(raw), indent=2)[:20000])
        return
    d = gql(
        "query{__schema{queryType{fields{name}}}"
        "types{name kind fields{name}}}"
    )
    json.dump(d, open(REF_SCHEMA, "w"))
    types = d["data"]["__schema"]["types"]
    print("types:", len(types))
    for t in types:
        if t.get("kind") not in ("OBJECT",):
            continue
        for f in t.get("fields") or []:
            n = (f.get("name") or "")
            if "asdk" in n.lower() or "widget" in n.lower():
                print(t["name"], "->", n)


if __name__ == "__main__":
    main()
