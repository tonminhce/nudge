#!/usr/bin/env python3
"""Read-only /metadata capture for the CODE / LOGIC_FUNCTION / MCP_TOOL step legs.

The behavioural half of #270 cannot be measured on the reference: running a step
persists a workflow run and its version rows, and the parity rule makes this
instance read-only. What IS measurable is the type surface, so this script lists
every type whose name mentions code, logic function or mcp, then dumps the fields
of the ones a workflow step could be built from. Nothing here writes.
"""

import json
import os
import re
import urllib.request

REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
OUT = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "reference-probe-270.json"
)

TYPES_QUERY = """
query ProbeTypeNames {
  __schema { types { name kind } }
}
"""

TYPE_QUERY = """
query ProbeType($name: String!) {
  __type(name: $name) {
    name
    kind
    description
    fields {
      name
      type { kind name ofType { kind name ofType { kind name } } }
    }
    inputFields {
      name
      type { kind name ofType { kind name ofType { kind name } } }
    }
    enumValues { name }
  }
}
"""

WANTED = re.compile(r"(code|logicfunction|logic-function|mcp)", re.IGNORECASE)

STEP_SHAPES = [
    "WorkflowActionType",
    "StepType",
    "WorkflowStepType",
]


def post(query, variables=None):
    with open(REF_TOKEN_FILE) as handle:
        creds = json.load(handle)

    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    request = urllib.request.Request(
        REF_ORIGIN + "/metadata",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + creds["token"],
            "Origin": creds.get("origin", REF_ORIGIN),
        },
        method="POST",
    )

    with urllib.request.urlopen(request, timeout=40) as response:
        return json.loads(response.read().decode())


def shape_of(name):
    try:
        response = post(TYPE_QUERY, {"name": name})
    except Exception as error:
        return {"requested": name, "error": repr(error)}

    shape = (response.get("data") or {}).get("__type")
    if shape is None:
        return {"requested": name, "absent": True, "errors": response.get("errors")}

    members = [
        {"name": field["name"], "type": field["type"]}
        for field in (shape.get("fields") or shape.get("inputFields") or [])
    ]
    return {
        "requested": name,
        "kind": shape["kind"],
        "members": members,
        "enumValues": [value["name"] for value in (shape.get("enumValues") or [])],
    }


def main():
    report = {"refOrigin": REF_ORIGIN, "path": "/metadata", "mutation": False}

    names_response = post(TYPES_QUERY)
    types = ((names_response.get("data") or {}).get("__schema") or {}).get("types") or []
    matches = [entry for entry in types if WANTED.search(entry.get("name", ""))]
    report["allTypeCount"] = len(types)
    report["nameMatches"] = matches
    report["shapes"] = [shape_of(entry["name"]) for entry in matches]
    report["stepTypeShapes"] = [shape_of(name) for name in STEP_SHAPES]

    with open(OUT, "w") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print("types_on_metadata=" + str(len(types)))
    print("name_matches=" + ",".join(sorted(entry["name"] for entry in matches)))
    for entry in report["shapes"]:
        members = entry.get("members") or []
        print(
            entry["requested"]
            + " kind=" + str(entry.get("kind"))
            + " members=" + (",".join(item["name"] for item in members) if members else "-")
        )
    for entry in report["stepTypeShapes"]:
        if entry.get("absent"):
            print(entry["requested"] + " ABSENT")
        else:
            print(entry["requested"] + " kind=" + str(entry.get("kind")))
    print("wrote " + OUT)


if __name__ == "__main__":
    main()
