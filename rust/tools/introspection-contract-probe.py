import argparse
import json
import sys
import urllib.error
import urllib.request

CREDS = "/tmp/nudge-ref-creds.json"
PORT_TOKEN = "/tmp/nudge-token-mine.json"

CASES = [
    ("schema", "{ __schema { queryType { name } } }"),
    ("type", '{ __type(name:"Query") { name } }'),
    ("typename", "{ __typename }"),
    ("mutation_typename", "mutation { __typename }"),
    ("aliased_typename", "query { a: __typename }"),
    ("nested_typename", "{ objects(paging:{first:1}) { edges { node { __typename } } } }"),
    ("unknown_root_with_selection", "{ bogusZzz { id } }"),
    ("unknown_root_bare", "{ bogusZzz }"),
    ("bare_schema", "{ __schema }"),
    ("bare_type", "{ __type }"),
    ("schema_unknown_subfield", "{ __schema { bogusZzz } }"),
    ("type_missing_argument", "{ __type { name } }"),
    ("type_kind_selection", "{ __schema { types { kind { name } } } }"),
    ("directive_locations", "{ __schema { directives { locations } } }"),
    ("schema_description", "{ __schema { description } }"),
    ("typename_next_to_schema", "{ __type(name:\"Query\") { name } __typename }"),
    ("subscription_schema", "subscription { __schema { queryType { name } } }"),
    ("subscription_typename", "subscription { __typename }"),
    ("meta_root_on_mutation", "mutation { __schema { queryType { name } } }"),
    ("capitalised_meta_root", "{ __Type(name:\"Query\") { name } }"),
    ("enum_meta_root", "{ __TypeKind }"),
]


def host_of(url):
    return url.split("://", 1)[1].split("/", 1)[0].split(":", 1)[0]


def call(target, host, token, query):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        target,
        data=json.dumps({"query": query, "variables": {}}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.load(resp)
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"raw": raw[:400]}
    except urllib.error.URLError as err:
        return None, {"unreachable": str(err.reason)}


def shape(status, body):
    out = {"httpStatus": status}
    errors = body.get("errors")
    if errors:
        out["status"] = "error"
        out["messages"] = [error.get("message") for error in errors]
        out["codes"] = [(error.get("extensions") or {}).get("code") for error in errors]
    elif body.get("data") is not None:
        out["status"] = "ok"
        out["data"] = body["data"]
    else:
        out["status"] = "empty"
        out["body"] = body
    return out


def refresh(creds):
    origin = creds["origin"]
    host = host_of(origin)
    base = origin.replace(host, "127.0.0.1")

    def post(query):
        req = urllib.request.Request(
            base + "/metadata",
            data=json.dumps({"query": query}).encode(),
            headers={"Content-Type": "application/json", "Host": host},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.load(resp)

    sign_in = post(
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"])
    )
    if not sign_in.get("data"):
        raise SystemExit("signIn failed: " + json.dumps(sign_in)[:240])
    entry = sign_in["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]
    exchanged = post(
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
    return creds


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--signed", action="store_true")
    parser.add_argument("--refresh", action="store_true")
    args = parser.parse_args()

    creds = json.load(open(CREDS))
    if args.refresh:
        creds = refresh(creds)
    ref_host = host_of(creds["origin"])
    ref_target = creds["origin"].replace(ref_host, "127.0.0.1") + "/metadata"
    port_token = json.load(open(PORT_TOKEN))["token"] if args.signed else None

    cases = {}
    for name, query in CASES:
        ref_status, ref_body = call(ref_target, ref_host, creds["accessToken"], query)
        anon_status, anon_body = call(ref_target, ref_host, None, query)
        entry = {
            "query": query,
            "referenceSigned": shape(ref_status, ref_body),
            "referenceAnonymous": shape(anon_status, anon_body),
        }
        if port_token:
            signed_status, signed_body = call(args.port, None, port_token, query)
            entry["portSigned"] = shape(signed_status, signed_body)
        port_status, port_body = call(args.port, None, None, query)
        entry["portAnonymous"] = shape(port_status, port_body)
        cases[name] = entry

    anonymous = [
        name for name, entry in cases.items() if entry["referenceAnonymous"] == entry["portAnonymous"]
    ]
    signed = (
        [
            name
            for name, entry in cases.items()
            if entry["referenceSigned"] == entry.get("portSigned")
        ]
        if port_token
        else []
    )
    diverged = [name for name, _ in CASES if name not in anonymous]
    signed_diverged = [name for name, _ in CASES if name not in signed]

    artifact = {
        "measuredAt": "2026-12-02",
        "reference": "http://127.0.0.1:3001/metadata (read-only, Host " + ref_host + ")",
        "port": args.port,
        "portToken": bool(port_token),
        "anonymousMatches": sorted(anonymous),
        "anonymousDiverges": sorted(diverged),
        "signedMatches": sorted(signed),
        "signedDiverges": sorted(signed_diverged),
        "cases": cases,
    }
    with open(args.out, "w") as handle:
        json.dump(artifact, handle, indent=2)
        handle.write("\n")
    print("cases:", len(CASES))
    print("anonymous match:", len(anonymous), "diverge:", len(diverged))
    print("signed match:", len(signed), "diverge:", len(signed_diverged))
    print("anonymous diverged:", json.dumps(diverged))


if __name__ == "__main__":
    sys.exit(main())
