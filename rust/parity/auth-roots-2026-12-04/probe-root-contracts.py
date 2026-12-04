#!/usr/bin/env python3
"""Read-only reference /metadata introspection for the auth roots this lane is wiring.

Prints, for each requested root: the reference's argument names with rendered types and
nullability, plus the rendered return type. Then for each requested object/input type: its
field (or inputField) names with rendered types. Nothing is mutated and no credential is printed.
"""
import json
import sys
import urllib.request

DEPTH = 6


def render(node):
    if not node:
        return "?"
    kind = node.get("kind")
    inner = node.get("ofType")
    if kind == "NON_NULL":
        return render(inner) + "!"
    if kind == "LIST":
        return "[" + render(inner) + "]"
    return node.get("name") or kind or "?"


def post(url, token, origin, document):
    body = json.dumps({"query": document}).encode()
    req = urllib.request.Request(url, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Authorization", "Bearer " + token)
    req.add_header("Host", origin)
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.loads(resp.read().decode())


def field_shape(parent, names, url, token, origin):
    wanted = ""
    if names:
        wanted = "("
    document = (
        "{ __type(name:\"%s\"){ name kind fields%s{name args%s{name type{kind name ofType{kind "
        "name ofType{kind name ofType{kind name ofType{kind name ofType{kind name}}}}}}} "
        "type{kind name ofType{kind name ofType{kind name ofType{kind name ofType{kind name "
        "ofType{kind name}}}}}}} } }"
    ) % (parent, wanted, wanted)
    answer = post(url, token, origin, document)
    node = (((answer.get("data") or {}).get("__type") or {}).get("fields")) or []
    for field in node:
        if names and field["name"] not in names:
            continue
        args = ", ".join(
            "%s: %s" % (arg["name"], render(arg["type"])) for arg in (field.get("args") or [])
        )
        print("ROOT %s.%s(%s) -> %s" % (parent, field["name"], args, render(field["type"])))
    return node


def type_shape(name, url, token, origin):
    document = (
        "{ __type(name:\"%s\"){ name kind description inputFields%s{name type{kind name ofType{"
        "kind name ofType{kind name ofType{kind name ofType{kind name ofType{kind name}}}}}}} "
        "fields%s{name type{kind name ofType{kind name ofType{kind name ofType{kind name "
        "ofType{kind name ofType{kind name}}}}}}} possibleTypes{name} } }"
    ) % (name, "", "")
    answer = post(url, token, origin, document)
    node = ((answer.get("data") or {}).get("__type"))
    if not node:
        print("TYPE %s = absent (%s)" % (name, json.dumps(answer.get("errors"))[:160]))
        return
    print("TYPE %s kind=%s" % (name, node.get("kind")))
    for field in (node.get("fields") or []):
        print("  field %s: %s" % (field["name"], render(field["type"])))
    for field in (node.get("inputFields") or []):
        print("  input %s: %s" % (field["name"], render(field["type"])))
    for member in (node.get("possibleTypes") or []):
        print("  member %s" % member["name"])


def main():
    token_file, roots_spec, types_spec = sys.argv[1], sys.argv[2], sys.argv[3]
    data = json.load(open(token_file))
    token, origin = data["token"], data["origin"]
    base = "http://127.0.0.1:3001"
    url = base + "/metadata"
    for spec in roots_spec.split(","):
        if not spec:
            continue
        parent, names = spec.split(":", 1)
        field_shape(parent, [n for n in names.split("|") if n], url, token, origin)
    for name in types_spec.split(","):
        if name:
            type_shape(name, url, token, origin)


main()
