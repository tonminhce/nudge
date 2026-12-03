#!/usr/bin/env python3
"""Scan the reference for the WAIT / wake-up contract surface on both GraphQL planes.

Read-only: the only documents sent are introspection queries and the one workflow-run read
whose root name the scan itself discovers. Nothing is mutated, nothing is provisioned.

  python3 scan-reference-wake-surface.py <token-file> <out-json>
"""

import json
import sys
import urllib.error
import urllib.request

PORT = "3001"
HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
PLANES = {
    "metadata": "/metadata",
    "core": "/graphql",
}
NEEDLES = ("workflow", "wake", "delay", "wait", "step", "trigger")


def post(plane_path, token, query, operation=None, variables=None):
    body = {"query": query}
    if operation:
        body["operationName"] = operation
    if variables:
        body["variables"] = variables
    req = urllib.request.Request(
        "http://127.0.0.1:%s%s" % (PORT, plane_path),
        data=json.dumps(body).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": HOST,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:400].decode("utf8", "replace")}


def type_names(doc):
    return [
        node["name"]
        for node in (doc.get("data") or {}).get("__schema", {}).get("types", [])
        if node.get("kind") in ("OBJECT", "ENUM", "UNION", "INTERFACE", "INPUT_OBJECT")
    ]


def main():
    token = json.load(open(sys.argv[1]))["token"]
    out = {"host": HOST, "planes": {}}

    for label, path in PLANES.items():
        scan = post(
            path,
            token,
            "{ __schema { types { kind name fields(includeDeprecated: true){ name } "
            "enumValues { name } inputFields { name } possibleTypes { name } } } }",
        )
        names = type_names(scan)
        hits = sorted(
            name
            for name in names
            if any(needle in name.lower() for needle in NEEDLES)
        )
        out["planes"][label] = {
            "reachable": "data" in scan,
            "totalTypes": len(names),
            "error": scan.get("errors") or scan.get("_body"),
            "wakeRelatedTypes": hits,
        }
        detail = {}
        for name in hits:
            detail[name] = post(
                path,
                token,
                "query TypeDetail($n:String!){ __type(name:$n){ kind name description "
                "fields(includeDeprecated:true){ name type { kind name ofType { kind name } } } "
                "enumValues { name } inputFields { name type { kind name ofType { kind name } } } "
                "possibleTypes { name } } }",
                "TypeDetail",
                {"n": name},
            )
        out["planes"][label]["typeDetail"] = detail

        root = post(
            path,
            token,
            "{ __schema { queryType { fields(includeDeprecated:true){ name "
            "args { name type { kind name ofType { kind name } } } } } "
            "mutationType { fields(includeDeprecated:true){ name "
            "args { name type { kind name ofType { kind name } } } } } } }",
        )
        data = (root.get("data") or {}).get("__schema") or {}
        for kind in ("queryType", "mutationType"):
            fields = (data.get(kind) or {}).get("fields") or []
            out["planes"][label][kind] = sorted(
                field["name"]
                for field in fields
                if any(needle in field["name"].lower() for needle in NEEDLES)
            )

    json.dump(out, open(sys.argv[2], "w"), indent=2, sort_keys=True)
    for label, plane in out["planes"].items():
        print(
            label,
            "reachable=%s types=%s wakeTypes=%s queryRoots=%s mutationRoots=%s"
            % (
                plane["reachable"],
                plane["totalTypes"],
                len(plane["wakeRelatedTypes"]),
                len(plane.get("queryType", [])),
                len(plane.get("mutationType", [])),
            )
        )


main()
