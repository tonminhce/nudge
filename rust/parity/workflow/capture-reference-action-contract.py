#!/usr/bin/env python3
"""Read-side capture for the workflow step types this lane ports.

The reference at NUDGE_REF_ORIGIN is read-only: this script only asks
introspection questions over /metadata and never sends a mutation. It records
the live WorkflowActionType enum in the order the server returns it, probes the
type names a step-settings contract would live under, and compares the enum
against the order the port declares in action_type.rs.

Usage:
  REF_TOKEN_FILE=/tmp/ref-token-creds.json \
    python3 rust/parity/workflow/capture-reference-action-contract.py
"""

import json
import os
import re
import urllib.request
from datetime import datetime, timezone

REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "reference-action-contract-2026-12-03.json")
ACTION_TYPE_SOURCE = os.path.normpath(
    os.path.join(HERE, "..", "..", "crates", "server", "src", "workflow", "actions", "action_type.rs")
)

ENUMS = ["WorkflowActionType", "WorkflowRunStatusEnum", "WorkflowStepStatusEnum"]

STEP_SETTING_NAMES = [
    "WorkflowStepSettings",
    "WorkflowActionSettings",
    "WaitForEventActionInput",
    "PickRecordActionInput",
    "WorkflowStep",
    "WorkflowStepInput",
]


def introspect(query):
    body = json.dumps({"query": query}).encode()
    token = json.load(open(REF_TOKEN_FILE))["token"]
    request = urllib.request.Request(
        REF_ORIGIN + "/metadata",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token,
            "Origin": REF_ORIGIN,
        },
    )
    with urllib.request.urlopen(request, timeout=40) as response:
        return json.loads(response.read().decode())


def type_shape(name):
    query = (
        'query { __type(name: "' + name + '") { name kind '
        'enumValues { name } fields { name } } }'
    )
    return (introspect(query).get("data") or {}).get("__type")


def port_declaration_order():
    source = open(ACTION_TYPE_SOURCE, encoding="utf-8").read()
    names = source.split("ALL_WORKFLOW_ACTION_TYPES", 1)
    if len(names) != 2:
        return []
    declared = re.findall(r'WorkflowActionType::(\w+)', names[1].split("];", 1)[0])
    strings = dict(
        (variant, value)
        for variant, value in re.findall(r'Self::(\w+)\s*=>\s*"([A-Z_]+)"', source)
    )
    return [strings.get(variant, variant) for variant in declared]


def main():
    enums = {}
    for name in ENUMS:
        shape = type_shape(name)
        if shape is None:
            enums[name] = {"resolved": False}
            continue
        enums[name] = {
            "resolved": True,
            "kind": shape.get("kind"),
            "values": [value["name"] for value in shape.get("enumValues") or []],
        }

    settings_shapes = {}
    for name in STEP_SETTING_NAMES:
        shape = type_shape(name)
        settings_shapes[name] = {
            "resolved": shape is not None,
            "kind": (shape or {}).get("kind"),
            "fields": [field["name"] for field in (shape or {}).get("fields") or []],
        }

    port_order = port_declaration_order()
    reference = enums["WorkflowActionType"].get("values", [])

    report = {
        "capturedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "origin": REF_ORIGIN,
        "plane": "/metadata",
        "readOnly": True,
        "queries": ["__type(name:) introspection only, no mutation was sent"],
        "enums": enums,
        "stepSettingCandidates": settings_shapes,
        "actionTypeComparison": {
            "referenceCount": len(reference),
            "portCount": len(port_order),
            "setEqual": sorted(reference) == sorted(port_order),
            "orderEqual": reference == port_order,
            "referenceOnly": [value for value in reference if value not in port_order],
            "portOnly": [value for value in port_order if value not in reference],
            "firstOrderDifference": next(
                (index for index, (left, right) in enumerate(zip(reference, port_order)) if left != right),
                None,
            ),
        },
    }

    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(OUT)
    print(json.dumps(report["actionTypeComparison"], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
