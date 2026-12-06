#!/usr/bin/env python3
"""Two-sided live re-measure for DT-4 (subfield rejection) and DT-21 (scalar return types).

Both halves are read from RUNNING planes: the reference /metadata on its own host and the lane
server's /metadata. Nothing is written to the reference - every query here is introspection or a
selection that the validator rejects before any resolver runs.

    REF_TOKEN_FILE=/tmp/ref-token-dto.json PORT_ORIGIN=http://127.0.0.1:3078 \
    PORT_TOKEN_FILE=/tmp/nudge-token-dto-field-parity.json \
    python3 rust/parity/dto-field-parity/tools/dt-remeasure.py
"""
import importlib.util
import json
import os
import sys
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir, os.pardir, os.pardir, os.pardir))
spec = importlib.util.spec_from_file_location("asd", ROOT + "/rust/tools/api-surface-diff.py")
asd = importlib.util.module_from_spec(spec)
spec.loader.exec_module(asd)

REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-dto.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3078")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "/tmp/nudge-token-dto-field-parity.json")
OUT = os.environ.get("OUT", ROOT + "/rust/parity/dto-field-parity/dt4-dt21-live-2026-12-06.json")

ref = json.load(open(REF_TOKEN_FILE))
port = json.load(open(PORT_TOKEN_FILE))
ref_origin, ref_host = asd.loopback(ref["origin"])
ref_url = ref_origin + "/metadata"
port_url = PORT_ORIGIN + "/metadata"

EIGHT = ["deleteOneRole", "deleteView", "deleteViewFilterGroup", "deleteViewSort",
         "destroyView", "destroyViewFilterGroup", "destroyViewSort", "updateWorkspaceMemberSettings"]
# Roots the port declares only in ROOT_TYPE_TEXTS: before the fix the validator never descended into
# them, so an invented subfield projected as null instead of being rejected.
DT4 = [("getRoles", "Role"), ("getRole", "Role"), ("webhooks", "Webhook"),
       ("validationRules", "ValidationRule"), ("navigationMenuItem", "NavigationMenuItem"),
       ("fields", "FieldConnection")]
BOGUS = "zzzBogusDt4"

TYPE_CHAIN = ('{ __type(name: "Mutation") { fields { name type { kind name ofType '
              '{ kind name ofType { kind name ofType { kind name } } } } } } }')


def answer(url, token, host, query):
    status, body = asd.post(url, token, host, query)
    return status, body


def fields_map(body):
    types = ((body or {}).get("data") or {}).get("__type") or {}
    return {f["name"]: f.get("type") for f in types.get("fields") or []}


def messages(body):
    return [e.get("message", "") for e in (body or {}).get("errors") or []]


out = {"measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
       "refOrigin": ref_origin, "refHost": ref_host, "portOrigin": PORT_ORIGIN,
       "tip": os.popen("git -C %s rev-parse HEAD" % ROOT).read().strip()}

# --- liveness: a dead token answers HTTP 200 with an error frame, so the payload is the proof.
st, alive = answer(ref_url, ref["token"], ref_host, TYPE_CHAIN)
ref_fields = fields_map(alive)
out["refMutationFieldCount"] = len(ref_fields)
out["refAlive"] = len(ref_fields) > 100
out["refErrors"] = messages(alive)[:2]
st, palive = answer(port_url, port["token"], None, TYPE_CHAIN)
port_fields = fields_map(palive)
out["portMutationFieldCount"] = len(port_fields)
out["portAlive"] = len(port_fields) > 100
out["portErrors"] = messages(palive)[:2]
print("ALIVE ref=%s(%d) port=%s(%d)" % (out["refAlive"], out["refMutationFieldCount"],
                                         out["portAlive"], out["portMutationFieldCount"]))
if not (out["refAlive"] and out["portAlive"]):
    print("REFUSAL: one plane did not answer, writing nothing over intact halves")
    sys.exit(2)


def render(node):
    if not node:
        return None
    if node.get("kind") == "NON_NULL":
        inner = render(node.get("ofType"))
        return (inner or "") + "!"
    if node.get("kind") == "LIST":
        return "[%s]" % (render(node.get("ofType")) or "")
    return node.get("name")


def leaf_scalar(node):
    while node:
        if node.get("kind") == "SCALAR":
            return node.get("name")
        node = node.get("ofType")
    return None


# --- DT-21: the same eight roots, both planes, the reference's own type expression.
rows = []
for name in EIGHT:
    ref_t, port_t = ref_fields.get(name), port_fields.get(name)
    rows.append({"root": name, "reference": render(ref_t), "port": render(port_t),
                 "refLeaf": leaf_scalar(ref_t), "portLeaf": leaf_scalar(port_t),
                 "equal": render(ref_t) == render(port_t)})
    print("DT21| %s ref=%s port=%s equal=%s" % (name, render(ref_t), render(port_t), rows[-1]["equal"]))
out["dt21"] = rows
out["dt21EqualCount"] = sum(1 for r in rows if r["equal"])
print("DT21_EQUAL=%d/%d" % (out["dt21EqualCount"], len(rows)))

# --- DT-4: the same invented subfield, both planes, same message shape.
legs = []
for root, type_name in DT4:
    q = "query T { %s { id %s } }" % (root, BOGUS)
    _, rb = answer(ref_url, ref["token"], ref_host, q)
    _, pb = answer(port_url, port["token"], None, q)
    rmsg = [m for m in messages(rb) if BOGUS in m]
    pmsg = [m for m in messages(pb) if BOGUS in m]
    want = 'Cannot query field "%s" on type "%s".' % (BOGUS, type_name)
    legs.append({"root": root, "type": type_name, "reference": rmsg, "port": pmsg,
                 "refRejects": bool(rmsg), "portRejects": bool(pmsg),
                 "portMessageMatchesReference": [m.startswith(want) for m in pmsg] == [True]})
    print("DT4| %s(%s) ref=%s port=%s" % (root, type_name, rmsg[:1], pmsg[:1]))
out["dt4"] = legs
out["dt4BothReject"] = sum(1 for l in legs if l["refRejects"] and l["portRejects"])
out["dt4MessageAgree"] = sum(1 for l in legs if l["portMessageMatchesReference"])
print("DT4_BOTH_REJECT=%d/%d DT4_MESSAGE_AGREE=%d/%d" % (
    out["dt4BothReject"], len(legs), out["dt4MessageAgree"], len(legs)))

# --- The pins this fold moves: the reference's own answer per case, so a pin change is justified by the
# contract rather than by the port's new behaviour.
PIN_LEGS = [
    ("fields_edges_selection", "query { fields { edges { node { id name } } } }", []),
    ("fields_edges_bare", "query { fields { edges } }",
     ['Field "edges" of type "[FieldEdge!]!" must have a selection of subfields.']),
    ("fields_pageinfo_bogus", "query { fields { pageInfo { zzzBogusDt4 } } }",
     ['Cannot query field "zzzBogusDt4" on type "PageInfo".']),
    ("fields_connection_bogus", "query { fields { zzzBogusDt4 } }",
     ['Cannot query field "zzzBogusDt4" on type "FieldConnection".']),
    ("signin_bogus_subfield", "mutation { signIn { accessToken } }",
     ['Cannot query field "accessToken" on type "AvailableWorkspacesAndAccessTokens".']),
    ("delete_webhook_escape",
     'mutation { deleteWebhook(id: "00000000-0000-0000-0000-000000000000") { zzzq } }',
     ['Cannot query field "zzzq" on type "Webhook".']),
]
pins = []
for label, query, expects in PIN_LEGS:
    _, rb = answer(ref_url, ref["token"], ref_host, query)
    _, pb = answer(port_url, port["token"], None, query)
    rmsg, pmsg = messages(rb), messages(pb)
    refHas = [any(e in m for m in rmsg) for e in expects]
    portHas = [any(e in m for m in pmsg) for e in expects]
    pins.append({"label": label, "query": query, "reference": rmsg, "port": pmsg,
                 "expects": expects,
                 "referenceAgrees": all(refHas),
                 "portAgrees": all(portHas)})
    print("PIN| %s refErrs=%d portErrs=%s refAgree=%s portAgree=%s" % (
        label, len(rmsg), len(pmsg), pins[-1]["referenceAgrees"], pins[-1]["portAgrees"]))
out["pinLegs"] = pins
out["pinLegsBothAgree"] = sum(1 for p in pins if p["referenceAgrees"] and p["portAgrees"])
print("PIN_LEGS_BOTH_AGREE=%d/%d" % (out["pinLegsBothAgree"], len(pins)))

# --- The surviving roots, named: what type does each plane carry for them, and does the port's served
# schema declare that type with fields at all? This is the difference between "the validator does not
# descend" and "the type the root resolves to is not in the port's registry".
QUERY_CHAIN = ('{ __type(name: "Query") { fields { name type { kind name ofType { kind name ofType '
               '{ kind name } } } } } }')
_, rq = answer(ref_url, ref["token"], ref_host, QUERY_CHAIN)
_, pq = answer(port_url, port["token"], None, QUERY_CHAIN)
ref_q, port_q = fields_map(rq), fields_map(pq)
res = []
for root in ["getRoles", "webhooks", "getRole", "validationRules", "navigationMenuItem"]:
    shape = {"root": root, "referenceType": render(ref_q.get(root)), "portType": render(port_q.get(root))}
    for tname in sorted({render(ref_q.get(root)), render(port_q.get(root))} - {None}):
        base = tname.strip("[]!")
        for plane, url_, tok, hh in (("reference", ref_url, ref["token"], ref_host),
                                     ("port", port_url, port["token"], None)):
            stq, tb = answer(url_, tok, hh, '{ __type(name: "%s") { name kind fields { name } } }' % base)
            tf = (((tb.get("data") or {}).get("__type") or {}) or {}).get("fields")
            shape["%s:%s" % (plane, base)] = {"kind": ((tb.get("data") or {}).get("__type") or {}).get("kind"),
                                              "fieldCount": len(tf) if isinstance(tf, list) else None,
                                              "messages": messages(tb)[:1]}
    res.append(shape)
    print("RES| %s" % json.dumps(shape, sort_keys=True)[:280])
out["dt4ResidueShapes"] = res

json.dump(out, open(OUT, "w"), indent=1, sort_keys=True)
print("WROTE=%s bytes=%d" % (OUT, os.path.getsize(OUT)))
