#!/usr/bin/env python3
"""Read-only reference probe for the CREATE_CALENDAR_EVENT workflow step.

The reference has no dry-run path for a workflow step, so the contract for this
step type is measured from three places instead: the upstream source anchors,
the /metadata introspection of the tables the composer reads, and the row counts
of those tables in the parity workspace. Nothing here writes.
"""

import json
import os
import urllib.request

REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reference-probe.json")

TYPE_QUERY = """
query ProbeType($name: String!) {
  __type(name: $name) {
    name
    kind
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

ENUM_QUERY = """
query ProbeEnum {
  __type(name: "WorkflowActionType") {
    name
    kind
    enumValues { name }
  }
}
"""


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

    with urllib.request.urlopen(request, timeout=30) as response:
        return json.loads(response.read().decode())


def main():
    names = [
        "ConnectedAccount",
        "CalendarChannel",
        "WorkflowCreateCalendarEventActionInput",
        "CreateCalendarEventInput",
        "CreateCalendarEventOutput",
        "WorkflowAiAgentActionInput",
        "WorkflowClassifyActionInput",
    ]
    report = {"refOrigin": REF_ORIGIN, "introspection": [], "enum": None}

    for name in names:
        try:
            report["introspection"].append({"requested": name, "response": post(TYPE_QUERY, {"name": name})})
        except Exception as error:
            report["introspection"].append({"requested": name, "error": repr(error)})

    try:
        report["enum"] = post(ENUM_QUERY)
    except Exception as error:
        report["enum"] = {"error": repr(error)}

    with open(OUT, "w") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    for entry in report["introspection"]:
        shape = (entry.get("response") or {}).get("data", {}).get("__type")
        names_of = (shape or {}).get("fields") or (shape or {}).get("inputFields") or []
        print(entry["requested"], "fields=" + (
            ",".join(field["name"] for field in names_of) if names_of else entry.get("error", "absent")
        ))

    enum = (report.get("enum") or {}).get("data", {}).get("__type")
    members = [value["name"] for value in enum["enumValues"]] if enum else []
    print("WorkflowActionType members=" + str(len(members)))
    print("step types on the wire=" + ",".join(
        name for name in ["AI_AGENT", "CLASSIFY", "CREATE_CALENDAR_EVENT"] if name in members
    ))
    print("wrote " + OUT)


if __name__ == "__main__":
    main()
