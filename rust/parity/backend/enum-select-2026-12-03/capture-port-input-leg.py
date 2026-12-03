"""Capture the port's input-leg declared kinds for the enum-typed fields (observation only).

usage: capture-port-input-leg.py <token-json> <base-url> <out-json>
"""

import json
import sys
import urllib.request

DEPTH = "kind name ofType{kind name ofType{kind name}}"

TYPES = [
    "TaskFilterInput",
    "TaskCreateInput",
    "TaskUpdateInput",
    "TaskOrderByInput",
    "OpportunityCreateInput",
    "WorkspaceMemberFilterInput",
]


def main():
    token = json.load(open(sys.argv[1]))
    base = sys.argv[2]
    out = {}
    for type_name in TYPES:
        query = (
            '{ __type(name: "%s") { name inputFields { name type { %s } } } }'
            % (type_name, DEPTH)
        )
        req = urllib.request.Request(
            base + "/graphql",
            data=json.dumps({"query": query}).encode(),
            headers={
                "Content-Type": "application/json",
                "Authorization": "Bearer " + token["token"],
            },
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=180) as resp:
            payload = json.loads(resp.read().decode())
        entry = (payload.get("data") or {}).get("__type")
        out[type_name] = (
            {f["name"]: f["type"] for f in entry.get("inputFields") or []}
            if entry
            else {"_errors": payload.get("errors")}
        )
    json.dump(out, open(sys.argv[3], "w"), indent=2)
    for type_name, fields in out.items():
        print(type_name, json.dumps(fields)[:220])


if __name__ == "__main__":
    main()
