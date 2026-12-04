#!/usr/bin/env python3
"""Two-sided wire proof for the two `deprecation-unmeasurable` rows (#310 / ledger type-absent).

The differ's deprecation leg reads the port's deprecation state out of its source registries, so a type
that the port DOES publish on the core wire still scores `type-absent`. This capture asks both planes the
same introspection question and records what the wire actually answers, so the row can be attributed to
the instrument rather than to a schema gap. Introspection only; nothing is written on either side.

  python3 rust/parity/type-absent-310-2026-12-04/capture-richtext-wire.py \
    --ref-token /tmp/ci290-ref-token.json --port-token /tmp/ci290-port-token.json \
    --out rust/parity/type-absent-310-2026-12-04/richtext-wire-proof.json
"""

import argparse
import json
import urllib.request

TYPES = ("RichText", "RichTextFilterInput")
DOCUMENT = (
    "query($name:String!){ __type(name:$name){ name kind "
    "fields(includeDeprecated:true){ name isDeprecated deprecationReason } "
    "inputFields(includeDeprecated:true){ name isDeprecated deprecationReason } } }"
)


def endpoint(token_file):
    token = json.load(open(token_file))
    host = token["origin"].split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host, token["token"]
    return token["origin"].rstrip("/"), None, token["token"]


def ask(base, host, token, name):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    body = json.dumps({"query": DOCUMENT, "variables": {"name": name}}).encode()
    with urllib.request.urlopen(
        urllib.request.Request(base + "/graphql", data=body, headers=headers, method="POST"),
        timeout=60,
    ) as response:
        payload = json.loads(response.read().decode())
    if payload.get("errors"):
        return {"errors": [e.get("message") for e in payload["errors"]]}
    typ = payload["data"]["__type"]
    if typ is None:
        return {"absent": True}
    members = typ.get("fields") or typ.get("inputFields") or []
    return {
        "kind": typ["kind"],
        "members": {
            m["name"]: {"isDeprecated": m["isDeprecated"], "reason": m.get("deprecationReason")}
            for m in members
        },
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ref-token", required=True)
    ap.add_argument("--port-token", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    ref = endpoint(args.ref_token)
    port = endpoint(args.port_token)
    out = {}
    for name in TYPES:
        rows = {"reference": ask(*ref, name), "port": ask(*port, name)}
        out[name] = rows
        for side, row in rows.items():
            deprecated = sorted(
                key for key, value in (row.get("members") or {}).items() if value["isDeprecated"]
            )
            print("%-20s %-10s kind=%-13s deprecated=%s" % (name, side, row.get("kind"), deprecated))
        print("   identical member sets: %s" % (
            sorted((rows["reference"].get("members") or {})) == sorted((rows["port"].get("members") or {}))))

    json.dump(out, open(args.out, "w"), indent=1, sort_keys=True)
    print("wrote", args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
