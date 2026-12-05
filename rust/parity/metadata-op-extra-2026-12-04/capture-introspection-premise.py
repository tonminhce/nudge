#!/usr/bin/env python3
"""Re-run only the legs that errored, plus the /core control, and prove the refusal identity.

The differ's `port/metadata/introspection-surface` row asserts the reference serves `__schema` and
`__type` to an authenticated caller. On the same endpoint, same credentials, same body shape the
reference answers a validation refusal, so this script re-probes each introspection leg twice (to
rule out a one-off transport failure), prints the reference's /core answer to the same query as the
control that the capability really exists there, and records the exact refusal frames.
"""

import json
import urllib.error
import urllib.request

REF_METADATA = "http://127.0.0.1:3001/metadata"
REF_CORE = "http://127.0.0.1:3001/core"
PORT_METADATA = "http://127.0.0.1:3095/metadata"
SIGNED_HOST = "290cc51b-9d59-4e3e-8778-183aefd29b53.localhost"

LEGS = [
    ("schema-types", "query { __schema { types { name } } }", "int", None),
    ("schema-query-fields", "query { __schema { queryType { fields { name } } } }", "int", None),
    ("type-query", 'query { __type(name: "Query") { name } }', "int", None),
    ("type-objects-connection", 'query { __type(name: "ObjectsConnection") { name kind } }', "int", None),
    ("type-workspace", 'query { __type(name: "Workspace") { name kind } }', "int", None),
    ("schema-directives", "query { __schema { directives { name } } }", "int", None),
    ("plain-root-control", "query { __typename }", "int", None),
]


def send(url, host, token, query):
    body = json.dumps({"query": query}).encode()
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=30) as res:
            raw = res.read()
            return res.status, res.headers.get("Content-Type"), len(raw), raw[:180].decode("utf-8", "replace").replace("\n", " ")
    except urllib.error.HTTPError as error:
        raw = error.read()
        return error.code, error.headers.get("Content-Type"), len(raw), raw[:180].decode("utf-8", "replace").replace("\n", " ")
    except Exception as error:  # noqa: BLE001
        return "ERR", type(error).__name__, 0, str(error)[:160]


def main():
    with open("/tmp/nudge-ref-creds.json") as handle:
        ref = json.load(handle)
    with open("/tmp/nudge-parity-creds.json") as handle:
        port = json.load(handle)

    def ref_token():
        body = json.dumps({
            "query": "mutation($e:String!$p:String!){signIn(email:$e,password:$p){tokens{accessToken}}}",
            "variables": {"e": ref["email"], "p": ref["password"]},
        }).encode()
        req = urllib.request.Request(
            REF_METADATA, data=body,
            headers={"Content-Type": "application/json", "Host": SIGNED_HOST}, method="POST")
        with urllib.request.urlopen(req, timeout=40) as res:
            return json.loads(res.read())["data"]["signIn"]["tokens"]["accessToken"]

    def port_token():
        body = json.dumps({
            "query": "mutation($e:String!$p:String!){signIn(email:$e,password:$p){tokens{accessToken}}}",
            "variables": {"e": port["email"], "p": port["password"]},
        }).encode()
        req = urllib.request.Request(
            PORT_METADATA, data=body, headers={"Content-Type": "application/json"}, method="POST")
        with urllib.request.urlopen(req, timeout=40) as res:
            return json.loads(res.read())["data"]["signIn"]["tokens"]["accessToken"]

    rt = ref_token()
    pt = port_token()
    print("TOKENS_MINTED=%d/%d" % (bool(rt), bool(pt)))
    for name, query, _, _ in LEGS:
        first = send(REF_METADATA, SIGNED_HOST, rt, query)
        second = send(REF_METADATA, SIGNED_HOST, rt, query)
        core = send(REF_CORE, SIGNED_HOST, rt, query)
        mine = send(PORT_METADATA, None, pt, query)
        print("LEG %s" % name)
        print("  ref/metadata try1 status=%s ct=%s bytes=%s body=%s" % first)
        print("  ref/metadata try2 status=%s ct=%s bytes=%s body=%s" % second)
        print("  ref/core     status=%s ct=%s bytes=%s body=%s" % core)
        print("  port/metadata status=%s ct=%s bytes=%s body=%s" % mine)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
