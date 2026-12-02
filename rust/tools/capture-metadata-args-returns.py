#!/usr/bin/env python3
"""Read-only leg: reference return types plus Boolean-shaped probes for the roots this lane tabled."""
import json
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
TOKEN_FILE = "/tmp/ref-token-creds.json"
OUT = "rust/parity/backend/metadata-args-2026-12-02-inputs.json"

ROOTS = """commandMenuItem navigationMenuItem getRole webhook fields validationRules
validationRulesReadingField deleteView destroyView deleteViewFilterGroup
destroyViewFilterGroup updateViewFilterGroup deleteOneRole createOneRole updateOneRole
updateWorkspaceMemberRole updateManyObjects upsertPermissionFlags createCommandMenuItem
updateCommandMenuItem deleteCommandMenuItem resetCommandMenuItem createNavigationMenuItem
createManyNavigationMenuItems updateNavigationMenuItem updateManyNavigationMenuItems
deleteNavigationMenuItem deleteManyNavigationMenuItems createViewGroup createManyViewGroups
updateViewGroup updateManyViewGroups deleteViewGroup destroyViewGroup createViewFieldGroup
createManyViewFieldGroups updateViewFieldGroup deleteViewFieldGroup destroyViewFieldGroup
createViewFilterGroup updateViewFilter deleteViewFilter destroyViewFilter createViewField
deleteViewField destroyViewField createViewSort deleteViewSort destroyViewSort
updateWorkspaceMemberSettings upsertObjectPermissions upsertFieldPermissions
upsertRowLevelPermissionRules""".split()

QUERY = """query RootTypes {
  __schema { mutationType { fields { name type { kind name ofType { kind name ofType { kind name } } } } } }
}"""

QUERY_Q = """query RootTypes {
  __schema { queryType { fields { name type { kind name ofType { kind name ofType { kind name } } } } } }
}"""


def post(query):
    token = json.load(open(TOKEN_FILE))["token"]
    body = json.dumps({"query": query, "variables": {}}).encode()
    request = urllib.request.Request(
        REF,
        data=body,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": HOST,
        },
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.loads(response.read().decode())


def type_text(node):
    if not node:
        return None
    if node.get("kind") == "NON_NULL":
        return (type_text(node.get("ofType")) or "") + "!"
    if node.get("kind") == "LIST":
        return "[" + (type_text(node.get("ofType")) or "") + "]"
    return node.get("name")


def main():
    returns = {}
    for query in (QUERY, QUERY_Q):
        payload = post(query)
        schema = (payload.get("data") or {}).get("__schema") or {}
        for holder in ("mutationType", "queryType"):
            for field in ((schema.get(holder) or {}).get("fields") or []):
                returns[field["name"]] = type_text(field["type"])
    picked = {name: returns.get(name) for name in ROOTS}
    artifact = json.load(open(OUT))
    artifact["referenceReturnTypes"] = {k: v for k, v in sorted(returns.items()) if k in ROOTS}
    with open(OUT, "w") as handle:
        json.dump(artifact, handle, indent=2, sort_keys=True)
        handle.write("\n")
    for name in ROOTS:
        print("%-34s %s" % (name, picked.get(name)))


if __name__ == "__main__":
    main()
