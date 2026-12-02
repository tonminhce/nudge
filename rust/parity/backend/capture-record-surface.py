#!/usr/bin/env python3
"""Compare the custom-object record mutation surface on both planes (read-only introspection)."""

import json
import urllib.request

PLANES = {
    "port": ("http://127.0.0.1:3041", "/tmp/nudge-token-ofn-3041.json"),
    "reference": ("http://127.0.0.1:3001", "/tmp/ref-token-ofn.json"),
}
QUERIES = {
    "mutation_roots": '{ __type(name:"Mutation"){ fields{ name args{ name } } } }',
    "query_roots": '{ __type(name:"Query"){ fields{ name args{ name } } } }',
    "create_payload": '{ __type(name:"CreateProbePayload"){ fields{ name type{ name kind ofType{ name } } } } }',
    "probe_type": '{ __type(name:"Probe"){ fields{ name } } }',
}


def gql(origin, token, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin + "/graphql",
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    return json.load(urllib.request.urlopen(request, timeout=60))


def main():
    out = {}
    for plane, (origin, token_file) in PLANES.items():
        token = json.load(open(token_file))["token"]
        out[plane] = {}
        for key, query in QUERIES.items():
            payload = gql(origin, token, query)
            if payload.get("errors"):
                out[plane][key] = {"errors": payload["errors"][:2]}
                print(plane, key, "ERRORS", json.dumps(payload["errors"])[:200])
                continue
            node = (payload.get("data") or {}).get("__type")
            if node is None:
                out[plane][key] = None
                print(plane, key, "-> __type null")
            elif "fields" in node:
                if key.endswith("roots"):
                    keep = ("probe", "probes", "createProbe", "updateProbe", "deleteProbe")
                    out[plane][key] = {
                        f["name"]: [a["name"] for a in f["args"]]
                        for f in node["fields"]
                        if f["name"] in keep
                    }
                else:
                    out[plane][key] = [
                        f["name"] for f in node["fields"]
                    ]
                print(plane, key, "->", json.dumps(out[plane][key])[:400])
            else:
                out[plane][key] = node
                print(plane, key, "->", json.dumps(node)[:300])
    with open(
        "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming/"
        "rust/parity/backend/record-mutation-surface-2026-12-03.json",
        "w",
    ) as handle:
        json.dump(out, handle, indent=2, sort_keys=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
