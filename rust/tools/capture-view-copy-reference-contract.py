"""Capture the live reference view-duplication contract through authenticated /metadata introspection.

Read-only: this script issues __type and Mutation-field introspection queries only.
Credentials come from a /tmp JSON file (origin + token); no token is written to the artifact.
"""

import json
import os
import sys
import urllib.request

ORIGIN_FILE = os.environ.get("NUDGE_REF_CREDS", "/tmp/ref-token-creds.json")
OUT_PATH = os.path.join(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
    "parity",
    "view-copy",
    "reference-contract.json",
)

INPUTS = [
    "CreateViewInput",
    "CreateViewFieldInput",
    "CreateViewFilterInput",
    "CreateViewFilterGroupInput",
    "CreateViewSortInput",
]

ENUMS = [
    "ViewVisibility",
    "ViewCalendarLayout",
    "ViewType",
    "ViewFilterGroupLogicalOperator",
    "ViewFilterOperand",
    "ViewKey",
    "AggregateOperations",
]

ROOT_MUTATIONS = [
    "createView",
    "createManyViewFields",
    "createViewFilter",
    "createViewFilterGroup",
    "createViewSort",
]

TYPE_SHAPE = "kind name ofType { kind name ofType { kind name ofType { kind name } } }"


def endpoint():
    return "http://127.0.0.1:3001/metadata"


def gql(query):
    creds = json.load(open(ORIGIN_FILE))
    request = urllib.request.Request(
        endpoint(),
        data=json.dumps({"query": query}).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + creds["token"],
        },
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        body = json.loads(response.read())
    if body.get("errors"):
        raise SystemExit("introspection error: " + json.dumps(body["errors"])[:600])
    return body["data"]


def type_shape(t):
    parts = []
    while t:
        parts.append({"kind": t.get("kind"), "name": t.get("name")})
        t = t.get("ofType")
    return parts


def render(shape):
    out = ""
    for part in reversed(shape):
        if part["kind"] in ("NON_NULL", "LIST"):
            out = ("[%s]" if part["kind"] == "LIST" else "%s!") % (out or "?")
        else:
            out = part["name"] or out or "?"
    return out


def inputs_contract():
    query = "query { %s }" % " ".join(
        '__t%d: __type(name: "%s") { name inputFields { name type { %s } } }'
        % (index, name, TYPE_SHAPE)
        for index, name in enumerate(INPUTS)
    )
    data = gql(query)
    result = {}
    for index, name in enumerate(INPUTS):
        raw = data.get("__t%d" % index) or {}
        fields = {}
        for field in raw.get("inputFields") or []:
            shape = type_shape(field["type"])
            fields[field["name"]] = render(shape)
        result[name] = fields
    return result


def enums_contract():
    query = "query { %s }" % " ".join(
        '__e%d: __type(name: "%s") { name kind enumValues { name } }'
        % (index, name)
        for index, name in enumerate(ENUMS)
    )
    data = gql(query)
    result = {}
    for index, name in enumerate(ENUMS):
        raw = data.get("__e%d" % index) or {}
        result[name] = [value["name"] for value in raw.get("enumValues") or []]
    return result


def mutations_contract():
    query = (
        "query { __schema { mutationType { fields { name args { name type { %s } } "
        "type { %s } } } } }" % (TYPE_SHAPE, TYPE_SHAPE)
    )
    data = gql(query)
    fields = data["__schema"]["mutationType"]["fields"]
    by_name = {field["name"]: field for field in fields}
    result = {}
    for name in ROOT_MUTATIONS:
        field = by_name.get(name)
        if not field:
            result[name] = None
            continue
        result[name] = {
            "args": {
                arg["name"]: render(type_shape(arg["type"])) for arg in field["args"]
            },
            "returns": render(type_shape(field["type"])),
        }
    return result, sorted(field["name"] for field in fields if "iewFilterGroup" in field["name"])


def main():
    inputs = inputs_contract()
    enums = enums_contract()
    mutations, filter_group_roots = mutations_contract()
    create_view = inputs.get("CreateViewInput") or {}
    artifact = {
        "source": {
            "origin": "http://127.0.0.1:3001",
            "endpoint": "/metadata",
            "method": "authenticated graphql introspection (read-only)",
            "credentialsFile": ORIGIN_FILE,
            "reference": "Twenty 2.61.0",
        },
        "inputs": inputs,
        "enums": enums,
        "mutations": mutations,
        "viewFilterGroupMutationRoots": filter_group_roots,
        "checks": {
            "CreateViewInput_has_isPrivate": "isPrivate" in create_view,
            "CreateViewInput_has_visibility": "visibility" in create_view,
            "CreateViewInput_has_key": "key" in create_view,
            "CreateViewInput_has_anyFieldFilterValue": "anyFieldFilterValue" in create_view,
            "CreateViewInput_has_calendarLayout": "calendarLayout" in create_view,
            "CreateViewFilterInput_has_viewFilterGroupId": "viewFilterGroupId"
            in (inputs.get("CreateViewFilterInput") or {}),
            "CreateViewFilterInput_has_positionInViewFilterGroup": "positionInViewFilterGroup"
            in (inputs.get("CreateViewFilterInput") or {}),
            "CreateViewFilterInput_has_relationTargetFieldMetadataId": "relationTargetFieldMetadataId"
            in (inputs.get("CreateViewFilterInput") or {}),
        },
    }
    os.makedirs(os.path.dirname(OUT_PATH), exist_ok=True)
    with open(OUT_PATH, "w") as handle:
        json.dump(artifact, handle, indent=2, sort_keys=True)
        handle.write("\n")
    print("REFERENCE_CAPTURED -> %s" % OUT_PATH)
    print("CreateViewInput fields: %s" % ", ".join(sorted(create_view)))
    print("CreateViewFilterInput fields: %s" % ", ".join(sorted(inputs["CreateViewFilterInput"])))
    print("CreateViewFilterGroupInput fields: %s" % ", ".join(sorted(inputs["CreateViewFilterGroupInput"])))
    for key, value in artifact["checks"].items():
        print("  %s = %s" % (key, value))
    return 0


if __name__ == "__main__":
    sys.exit(main())
