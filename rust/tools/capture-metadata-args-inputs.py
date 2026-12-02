#!/usr/bin/env python3
"""Second read-only leg: input-object shapes and argument behaviour on the reference /metadata."""
import json
import sys
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
TOKEN_FILE = "/tmp/ref-token-creds.json"

INPUTS = """FieldFilter ObjectFilter CursorPaging CreateCommandMenuItemInput
UpdateCommandMenuItemInput CreateNavigationMenuItemInput UpdateOneNavigationMenuItemInput
CreateViewFieldGroupInput UpdateViewFieldGroupInput DeleteViewFieldGroupInput
DestroyViewFieldGroupInput CreateViewGroupInput UpdateViewGroupInput DeleteViewGroupInput
DestroyViewGroupInput CreateViewFilterGroupInput UpdateViewFilterGroupInput
DeleteViewFilterInput DestroyViewFilterInput DestroyViewFilterGroupInput
DestroyViewFieldInput DestroyViewSortInput DeleteViewSortInput UpdateViewSortInput
CreateRoleInput UpdateRoleInput UpdateWorkspaceMemberSettingsInput
UpsertObjectPermissionsInput UpsertFieldPermissionsInput UpsertPermissionFlagsInput
UpsertRowLevelPermissionRulesInput UpdateOneObjectInput AppKeyValueScope""".split()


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
    return "%s" % inner


Q = ('query($n:String!){ __type(name:$n){ name kind inputFields(includeDeprecated: true)'
   '{ name defaultValue type { %s } } } }' % chain(4))

DOCS = [
    ("objects-no-args", "query { objects { edges { node { id } } pageInfo { hasNextPage } } }"),
    ("fields-no-args", "query { fields { edges { node { id } } } }"),
    ("fields-first-1", "query { fields(paging: { first: 1 }) { edges { node { id } } } }"),
    ("fields-filter-id-in", "query { fields(filter: {id: {in: []}}) { edges { node { id } } } }"),
    ("objects-filter-name-eq", 'query { objects(filter: {name: {eq: "person"}}) { edges { node { name } } } }'),
    ("agentRuns-no-limit", "query($agentId: UUID!){ agentRuns(agentId: $agentId){ edges { node { id } } } }"),
    ("appKeyValue-no-scope", "query { appKeyValue(key: \"missing-key\") { key value } }"),
    ("appKeyValue-wrong-scope-type", "query { appKeyValue(key: \"k\", scope: NOPE) { key } }"),
    ("exportApplication-no-flags", 'query { exportApplication(universalIdentifier: "00000000-0000-0000-0000-000000000000") { application { name } } }'),
    ("getRole-empty-uuid", 'query { getRole(id: "") { id } }'),
    ("fields-unknown-filter-key", "query { fields(filter: {nope: {eq: 1}}) { edges { node { id } } } }"),
    ("objects-first-0", "query { objects(paging: { first: 0 }) { edges { node { id } } } }"),
]


def main():
    shapes = {}
    for name in INPUTS:
        status, body = post(Q, {"n": name})
        t = (body.get("data") or {}).get("__type")
        if not t:
            shapes[name] = {"missing": True, "errors": body.get("errors")}
            continue
        shapes[name] = {
            "kind": t.get("kind"),
            "fields": [
                {
                    "name": f["name"],
                    "type": type_text(f.get("type")),
                    "required": (f.get("type") or {}).get("kind") == "NON_NULL",
                    "default": f.get("defaultValue"),
                }
                for f in (t.get("inputFields") or [])
            ],
        }

    documents = []
    for name, query in DOCS:
        variables = {"agentId": "00000000-0000-0000-0000-000000000000"} if "agentRuns" in name else {}
        status, body = post(query, variables)
        documents.append({"name": name, "request": {"query": query, "variables": variables},
                          "http": status, "response": body})
        errs = body.get("errors")
        print("%-28s http=%s %s" % (name, status, (json.dumps(errs)[:220] if errs else "ok")), file=sys.stderr)

    out = {"inputShapes": shapes, "documents": documents}
    path = sys.argv[1] if len(sys.argv) > 1 else "rust/parity/backend/metadata-args-2026-12-02-inputs.json"
    json.dump(out, open(path, "w"), indent=1, sort_keys=True)
    print("wrote", path, file=sys.stderr)


if __name__ == "__main__":
    main()
