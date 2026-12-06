#!/usr/bin/env python3
"""Write the reference half of the DT-4 / DT-21 two-sided proof as a committed artifact.

The liveness read runs first and the file is only written when it returns a countable answer: an expired
token answers HTTP 200 with an UNAUTHENTICATED frame, which would produce a well-formed artifact full of
empty selector results and exit 0. No token value is written anywhere in the artifact.
"""
import importlib.util
import json
import os
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)),
                                    *([os.pardir] * 4)))
spec = importlib.util.spec_from_file_location("asd", ROOT + "/rust/tools/api-surface-diff.py")
asd = importlib.util.module_from_spec(spec)
spec.loader.exec_module(asd)

ref = json.load(open(os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-dto.json")))
origin, host = asd.loopback(ref["origin"])
url = origin + "/metadata"
EIGHT = ["deleteOneRole", "deleteView", "deleteViewFilterGroup", "deleteViewSort",
         "destroyView", "destroyViewFilterGroup", "destroyViewSort", "updateWorkspaceMemberSettings"]
DT4 = [("getRoles", "Role"), ("getRole", "Role"), ("webhooks", "Webhook"),
       ("validationRules", "ValidationRule"), ("navigationMenuItem", "NavigationMenuItem")]


def ask(query):
    status, body = asd.post(url, ref["token"], host, query)
    return status, body or {}


def errs(body):
    return [e.get("message", "") for e in body.get("errors") or []]


def render(node):
    if not node:
        return None
    if node.get("kind") == "NON_NULL":
        return (render(node.get("ofType")) or "") + "!"
    if node.get("kind") == "LIST":
        return "[%s]" % (render(node.get("ofType")) or "")
    return node.get("name")


status, live = ask('{ __type(name: "Mutation") { fields { name } } }')
mutation_fields = (((live.get("data") or {}).get("__type") or {}).get("fields") or [])
if len(mutation_fields) < 100:
    raise SystemExit("ABORT: the reference did not answer countably (status=%s errs=%s) - "
                     "a dead token would otherwise write an empty artifact at rc 0"
                     % (status, errs(live)[:2]))

out = {
    "captured_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
    "reference_origin": origin,
    "workspace_id": ref.get("workspaceId"),
    "liveness_mutation_field_count": len(mutation_fields),
    "note": "Reference half of the DT-4 subfield-rejection and DT-21 root return-type proof. "
            "Captured against the live twenty-ref /metadata with a lane-minted token; no token value "
            "is stored here.",
}

# DT-21: the reference's own Field.type rendering for the eight roots.
q = ('{ __type(name: "Mutation") { fields { name type { kind name ofType { kind name ofType '
     '{ kind name ofType { kind name } } } } } } }')
status, body = ask(q)
types = {f["name"]: render(f.get("type"))
         for f in (((body.get("data") or {}).get("__type") or {}).get("fields") or [])}
out["dt21_reference_return_types"] = {"status": status,
                                      "root_errors": errs(body),
                                      "roots": {n: types.get(n) for n in EIGHT}}

# DT-4: the reference rejects an invented subfield on each ROOT_TYPE_TEXTS-only root.
rej = {}
for root, type_name in DT4 + [("deleteWebhook", "Webhook")]:
    if root == "deleteWebhook":
        query = 'mutation { deleteWebhook(id: "00000000-0000-0000-0000-000000000000") { zzzq } }'
    else:
        query = 'query { %s { id zzzBogusDt4 } }' % root
    st, b = ask(query)
    rej[root] = {"queriedType": type_name, "status": st, "messages": errs(b)}
out["dt4_reference_rejections"] = rej

# The FieldConnection leg the pins exercise: edges/pageInfo are object-typed on the reference, so a
# selection under them must validate rather than read as a scalar leaf.
fc = {}
for label, query in [
    ("edges_with_selection", "query { fields { edges { node { id name } } } }"),
    ("edges_bare", "query { fields { edges } }"),
    ("pageInfo_with_selection", "query { fields { pageInfo { hasNextPage } } }"),
    ("pageInfo_bogus_subfield", "query { fields { pageInfo { zzzBogusDt4 } } }"),
    ("connection_bogus_subfield", "query { fields { zzzBogusDt4 } }"),
    ("signIn_bogus_subfield", "mutation { signIn { accessToken } }"),
]:
    st, b = ask(query)
    fc[label] = {"status": st, "messages": errs(b), "dataKeys": list(b.get("data") or {})}
out["field_connection_and_signin_legs"] = fc

path = ROOT + "/rust/parity/dto-field-parity/reference-two-sided-2026-12-06.json"
with open(path, "w", encoding="utf8") as fh:
    json.dump(out, fh, indent=1, sort_keys=True)
print("WROTE=%s bytes=%d" % (path, os.path.getsize(path)))
print("DT21=%s" % json.dumps(out["dt21_reference_return_types"]["roots"], sort_keys=True))
print("FC_LEGS=%s" % json.dumps({k: len(v["messages"]) for k, v in fc.items()}, sort_keys=True))
print("TOKEN_IN_ARTIFACT=%s" % (ref["token"][:12] in open(path, encoding="utf8").read()))
