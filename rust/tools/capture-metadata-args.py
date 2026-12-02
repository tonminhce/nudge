#!/usr/bin/env python3
"""Read-only capture of the reference /metadata argument contract.

Leg 1 introspects the reference /metadata schema for the roots whose argument shape the
differ flags. Leg 2 drives real documents (no arguments that could persist anything) to
record the verbatim validation wording for a missing or mistyped argument.
"""
import json
import sys
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
TOKEN_FILE = "/tmp/ref-token-creds.json"

ROOTS = """commandMenuItem fields getRole navigationMenuItem validationRules
validationRulesReadingField webhook objects checkoutSession
completeBookCallOnboardingStep createSubscriptionPaymentIntent deleteAppKeyValue
skipSyncEmailOnboardingStep agentRuns appKeyValue exportApplication
createCommandMenuItem createManyNavigationMenuItems createManyViewFieldGroups
createManyViewGroups createNavigationMenuItem createOneRole createViewFieldGroup
createViewFilterGroup createViewGroup deleteCommandMenuItem
deleteManyNavigationMenuItems deleteNavigationMenuItem deleteOneRole deleteView
deleteViewFieldGroup deleteViewFilter deleteViewFilterGroup deleteViewGroup
deleteViewSort destroyView destroyViewField destroyViewFieldGroup destroyViewFilter
destroyViewFilterGroup destroyViewGroup destroyViewSort resetCommandMenuItem
updateCommandMenuItem updateManyNavigationMenuItems updateManyObjects
updateManyViewGroups updateNavigationMenuItem updateOneRole updateViewFieldGroup
updateViewFilterGroup updateViewGroup updateWorkspaceMemberRole
updateWorkspaceMemberSettings upsertFieldPermissions upsertObjectPermissions
upsertPermissionFlags upsertRowLevelPermissionRules""".split()


def post(query, variables=None):
    token = json.load(open(TOKEN_FILE))["token"]
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    req = urllib.request.Request(
        REF,
        data=body,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + token,
            "host": HOST,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, json.loads(resp.read().decode())
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode()
        try:
            return exc.code, json.loads(raw)
        except ValueError:
            return exc.code, {"raw": raw[:2000]}


def unwrap(node):
    while node and not node.get("name"):
        node = node.get("ofType")
    return node or {}


def type_text(node):
    if not node:
        return None
    if node.get("kind") == "NON_NULL":
        return (type_text(node.get("ofType")) or "") + "!"
    if node.get("kind") == "LIST":
        return "[" + (type_text(node.get("ofType")) or "") + "]"
    return node.get("name")


def chain(depth):
    inner = "kind name"
    for _ in range(depth):
        inner = "kind name ofType { %s }" % inner
    return "type { %s }" % inner


def capture_specs():
    query = (
        'query($n:String!){ __type(name:$n){ name fields(includeDeprecated: true)'
        '{ name args(includeDeprecated: true){ name isDeprecated defaultValue %s } } } }'
        % chain(3)
    )
    out = {}
    for op in ROOTS:
        for kind in ("Query", "Mutation"):
            status, body = post(query, {"n": kind})
            fields = (((body.get("data") or {}).get("__type") or {}).get("fields")) or []
            hit = next((f for f in fields if f["name"] == op), None)
            if not hit:
                continue
            args = {}
            for a in hit.get("args") or []:
                node = a.get("type") or {}
                args[a["name"]] = {
                    "type": type_text(node),
                    "namedType": unwrap(node).get("name"),
                    "innerKind": unwrap(node).get("kind"),
                    "required": node.get("kind") == "NON_NULL",
                    "default": a.get("defaultValue"),
                }
            out.setdefault(op, {})[kind] = args
    return out


def main():
    specs = capture_specs()
    print("roots captured: %d/%d" % (len(specs), len(ROOTS)), file=sys.stderr)

    documents = []

    def record(name, query, variables=None):
        status, body = post(query, variables)
        documents.append({
            "name": name,
            "request": {"query": query, "variables": variables or {}},
            "http": status,
            "response": body,
        })
        print("%-46s http=%s" % (name, status), file=sys.stderr)

    record("missing-arg-getRole", "query { getRole { id } }")
    record("missing-arg-commandMenuItem", "query { commandMenuItem { id } }")
    record("missing-arg-webhook", "query { webhook { id } }")
    record("missing-arg-navigationMenuItem", "query { navigationMenuItem { id } }")
    record("missing-arg-validationRules", "query { validationRules { id } }")
    record(
        "missing-arg-validationRulesReadingField",
        "query { validationRulesReadingField { id } }",
    )
    record("objects-without-args", "query { objects { id } }")
    record("fields-without-args", "query { fields { id } }")
    record("fields-paging-first-1", "query { fields(paging: { first: 1 }) { edges { node { id } } } }")
    record("fields-paging-first-2", "query { fields(paging: { first: 2 }) { edges { node { id } } } }")
    record("fields-filter-name", 'query { fields(filter: {name: {eq: "firstName"}}) { edges { node { id name } } } }')
    record("fields-filter-empty", "query { fields(filter: {}) { edges { node { id } } } }")
    record("objects-paging-first-1", "query { objects(paging: { first: 1 }) { edges { node { id } } } }")
    record("objects-filter-empty", "query { objects(filter: {}, paging: {first: 10}) { edges { node { id } } } }")
    record("unknown-arg-on-fields", "query { fields(nonsense: 1) { edges { node { id } } } }")
    record("wrong-type-arg-getRole", 'query { getRole(id: "not-a-uuid") { id } }')
    record("var-missing-arg", "query($id: UUID!){ getRole(id: $id) { id } }", {})
    record(
        "var-type-mismatch",
        "query($id: String!){ getRole(id: $id) { id } }",
        {"id": "x"},
    )

    out = {
        "capturedFrom": REF,
        "host": HOST,
        "note": "read-only: introspection plus argument-shape documents; no persisting mutation sent",
        "referenceArgSpecs": specs,
        "documents": documents,
    }
    path = sys.argv[1] if len(sys.argv) > 1 else "rust/parity/backend/metadata-args-2026-12-02.json"
    with open(path, "w") as fh:
        json.dump(out, fh, indent=1, sort_keys=True)
    print("wrote", path, file=sys.stderr)


if __name__ == "__main__":
    main()
