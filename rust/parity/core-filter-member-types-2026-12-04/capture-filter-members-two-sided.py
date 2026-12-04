#!/usr/bin/env python3
"""Two-sided live capture of `<Object>FilterInput` member typing and the core cursor shapes.

Reads only: every request is a `__type` introspection document, so no row is written on either side.

  python3 capture-filter-members-two-sided.py <ref-token-json> <port-token-json> <port-base> <out-json>

For each shared workspace object the script asks BOTH servers for the ordered
`name:rendered-type` list of `<Object>FilterInput`, and for the cursor shapes it asks for
`PageInfo.{startCursor,endCursor}` and `<Object>Edge.cursor`. A member is scored `agree` only when
the two lists are equal element-for-element in name, rendered type and order.

An object the port has no `FilterInput` for is reported as `PORT_ABSENT` and excluded from the
member score - that is a seed gap (the parity workspace was created before `opportunity` landed in
`standard_objects.rs`), not a typing divergence, and counting it as a difference would hide the
number this capture exists to produce.

`AGREE n/m` is the headline for filter members, `CURSOR k/6` for the cursor pair.
"""

import json
import sys
import urllib.parse
import urllib.request

REF_BASE = "http://127.0.0.1:3001"
OBJECTS = ["person", "company", "task", "note", "workspaceMember", "opportunity"]
TYPE_REF = (
    "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
)
INPUT_DOC = 'query { __type(name: "%s") { kind name inputFields { name type { %s } } } }'
FIELD_DOC = 'query { __type(name: "%s") { kind name fields { name type { %s } } } }'


def render(node):
    if not node:
        return "?"
    kind = node.get("kind")
    if kind == "NON_NULL":
        return render(node.get("ofType")) + "!"
    if kind == "LIST":
        return "[" + render(node.get("ofType")) + "]"
    return node.get("name") or "?"


def pascal(name):
    return "".join(part[:1].upper() + part[1:] for part in name.replace("_", " ").split())


def post(side, token, path, doc):
    base = REF_BASE if side == "reference" else PORT_BASE
    headers = {"content-type": "application/json", "authorization": "Bearer " + token,
               "cookie": "token=%s" % token}
    if side == "reference":
        headers["host"] = REF_HOST
    req = urllib.request.Request(base + path, data=json.dumps({"query": doc}).encode(),
                                 headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=60) as response:
        return json.loads(response.read().decode())


def members(side, token, type_name):
    body = post(side, token, "/graphql", INPUT_DOC % (type_name, TYPE_REF))
    spec = (body.get("data") or {}).get("__type")
    if not spec:
        return None
    return ["%s:%s" % (f["name"], render(f.get("type"))) for f in (spec.get("inputFields") or [])]


def field_types(side, token, type_name):
    body = post(side, token, "/graphql", FIELD_DOC % (type_name, TYPE_REF))
    spec = (body.get("data") or {}).get("__type")
    if not spec:
        return None
    return {f["name"]: render(f.get("type")) for f in (spec.get("fields") or [])}


def main():
    global PORT_BASE, REF_HOST
    ref = json.load(open(sys.argv[1]))
    REF_HOST = urllib.parse.urlparse(ref["origin"]).netloc
    port_token = json.load(open(sys.argv[2]))["token"]
    PORT_BASE = sys.argv[3]
    out = sys.argv[4]
    result = {}
    agreed = typing_only = differed = 0
    absent = []
    for obj in OBJECTS:
        type_name = "%sFilterInput" % pascal(obj)
        left = members("reference", ref["token"], type_name)
        right = members("port", port_token, type_name)
        if right is None or left is None:
            absent.append("%s(%s)" % (type_name, "ref" if left is None else "port"))
            result[obj] = {"type": type_name, "status": "PORT_ABSENT" if right is None else "REFERENCE_ABSENT",
                           "reference": left, "port": right}
            continue
        ordered_equal = left == right
        set_equal = sorted(left) == sorted(right)
        status = "agree" if ordered_equal else ("typing-agree-order-differ" if set_equal else "differ")
        agreed += 1 if ordered_equal else 0
        typing_only += 1 if (set_equal and not ordered_equal) else 0
        differed += 1 if not set_equal else 0
        result[obj] = {"type": type_name, "status": status, "orderedEqual": ordered_equal,
                       "setEqual": set_equal,
                       "reference": left, "port": right,
                       "referenceOnly": sorted(set(left) - set(right)),
                       "portOnly": sorted(set(right) - set(left))}
        if not set_equal:
            print("DIFFER %s" % type_name)
            for index in range(max(len(left), len(right))):
                if left[index:index + 1] != right[index:index + 1]:
                    print("   slot %d ref=%s port=%s" % (index, left[index:index + 1], right[index:index + 1]))
        elif not ordered_equal:
            print("ORDER ONLY %s (same name:type pairs, different sequence)" % type_name)
    cursor = {}
    page = {}
    for side, token in (("reference", ref["token"]), ("port", port_token)):
        page[side] = field_types(side, token, "PageInfo")
    cursor["PageInfo"] = {"reference": page.get("reference"), "port": page.get("port")}
    cursor_ok = bool(
        page.get("reference") and page.get("port")
        and page["reference"].get("startCursor") == page["port"].get("startCursor") == "ConnectionCursor"
        and page["reference"].get("endCursor") == page["port"].get("endCursor") == "ConnectionCursor"
    )
    edges = {}
    edge_ok = 0
    edge_total = 0
    for obj in OBJECTS:
        type_name = "%sEdge" % pascal(obj)
        left = field_types("reference", ref["token"], type_name)
        right = field_types("port", port_token, type_name)
        edges[obj] = {"reference": (left or {}).get("cursor"), "port": (right or {}).get("cursor")}
        if left is None or right is None:
            continue
        edge_total += 1
        if left.get("cursor") == right.get("cursor") == "Cursor!":
            edge_ok += 1
        else:
            print("CURSOR DIFFER %s ref=%s port=%s" % (type_name, left.get("cursor"), right.get("cursor")))
    json.dump({"referenceBase": REF_BASE, "referenceHostHeader": REF_HOST, "portBase": PORT_BASE,
               "readOnly": True, "objects": OBJECTS, "filterInputs": result,
               "absent": absent, "pageInfo": cursor, "edges": edges},
              open(out, "w"), indent=2, sort_keys=True)
    print("AGREE %d/%d (typing-agree-order-differ %d, differ %d, absent %s)"
          % (agreed, agreed + typing_only + differed, typing_only, differed, ",".join(absent) or "none"))
    print("CURSOR pageinfo=%s edges=%d/%d" % ("ok" if cursor_ok else "DIFFER", edge_ok, edge_total))
    print("CAPTURED %s" % out)


main()
