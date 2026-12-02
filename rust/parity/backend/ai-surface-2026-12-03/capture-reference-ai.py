#!/usr/bin/env python3
"""Capture the reference AI surface (read-only) into dated artifacts.

Traffic is introspection and arg-less / invalid-by-construction reads only.
No mutation is ever sent, so no row can be written to the reference.
"""
import json
import os
import sys
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
CREDS = os.environ.get("REF_CREDS", "/tmp/ref-token-creds.json")
AI_KEYS = (
    "agent",
    "chat",
    "ai",
    "tool",
    "inbox",
    "run",
    "generate",
    "thread",
    "usage",
    "credit",
    "model",
    "systemprompt",
    "mcp",
    "skill",
    "llm",
    "message",
)

creds = json.load(open(CREDS))
host = creds["origin"].split("://", 1)[1]
ORIGIN = "http://127.0.0.1:3001"


def post(path, query, variables=None, token=None):
    headers = {"Content-Type": "application/json", "Host": host}
    auth = creds["token"] if token is None else token
    if auth:
        headers["Authorization"] = "Bearer " + auth
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    req = urllib.request.Request(
        ORIGIN + path,
        data=json.dumps(payload).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=180) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", "replace")
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {"_raw": raw[:2000]}
    except Exception as e:  # transport failure is a measured outcome too
        return 0, {"_transport": str(e)[:400]}


def is_ai(name):
    low = name.lower()
    return any(k in low for k in AI_KEYS)


SCHEMA_TYPES = "{ __schema { types { name kind } queryType { name } mutationType { name } subscriptionType { name } } }"


def type_ref(node):
    """Flatten a GraphQL introspection type node into the SDL-ish string."""
    if node is None:
        return None
    if node.get("name"):
        return node["name"]
    inner = type_ref(node.get("ofType"))
    if node.get("kind") == "NON_NULL":
        return (inner or "") + "!"
    if node.get("kind") == "LIST":
        return "[" + (inner or "") + "]"
    return inner


def type_tree(depth=7):
    """Build a bounded recursion of the __Type.ofType chain to `depth` levels."""
    node = "name kind"
    for _ in range(depth - 1):
        node = "kind name ofType { %s }" % node
    return node


TYPE_TREE = type_tree()
ROOT_ARG_TREE = "kind name ofType { %s }" % TYPE_TREE


def root_fields(plane, kind):
    q = (
        '{ __type(name: "%s") { fields { name args { name defaultValue type { %s } }'
        " type { %s } } } }" % (kind, ROOT_ARG_TREE, TYPE_TREE)
    )
    st, body = post(plane, q)
    fields = (((body.get("data") or {}).get("__type") or {}).get("fields")) or []
    out = []
    for f in fields:
        args = {}
        for a in f.get("args") or []:
            args[a["name"]] = {
                "type": type_ref(a.get("type")),
                "default": a.get("defaultValue"),
            }
        out.append(
            {
                "op": f["name"],
                "kind": kind,
                "args": args,
                "returnType": type_ref(f.get("type")),
            }
        )
    return st, body, out


def full_type_query():
    return (
        "query($name: String!) { __type(name: $name) { name kind description"
        " fields(includeDeprecated: true) { name type { %s } }"
        " inputFields { name defaultValue type { %s } }"
        " enumValues(includeDeprecated: true) { name description }"
        " interfaces { name } } }" % (TYPE_TREE, TYPE_TREE)
    )


def main():
    report = {}

    # ---- family 1: every AI root on both planes, with args -----------------
    roots = {}
    for plane in ("/metadata", "/graphql"):
        st, body, all_fields = root_fields(plane, "Query")
        mq, mq_body, mut_fields = root_fields(plane, "Mutation")
        sq, sq_body, sub_fields = root_fields(plane, "Subscription")
        rows = []
        for f in all_fields + mut_fields + sub_fields:
            if is_ai(f["op"]):
                rows.append(f)
        roots[plane] = {
            "request": (
                'POST %s { __type(name:"Query"){ fields{name args{name type{...} defaultValue} } } }'
                " and the same for Mutation, Subscription" % plane
            ),
            "http": {"Query": st, "Mutation": mq, "Subscription": sq},
            "totals": {
                "Query": len(all_fields),
                "Mutation": len(mut_fields),
                "Subscription": len(sub_fields),
            },
            "aiRoots": sorted(rows, key=lambda r: (r["kind"], r["op"])),
        }
    report["roots"] = roots

    # ---- family 2: every AI-named type, full shape -------------------------
    types_family = {}
    for plane in ("/metadata", "/graphql"):
        st, body = post(plane, SCHEMA_TYPES)
        schema = (body.get("data") or {}).get("__schema") or {}
        all_types = schema.get("types") or []
        ai_types = [
            t
            for t in all_types
            if is_ai(t["name"]) and not t["name"].startswith("__")
        ]
        shapes = {}
        full_type = full_type_query()
        for t in ai_types:
            s, sb = post(plane, full_type, {"name": t["name"]})
            node = (sb.get("data") or {}).get("__type")
            if not node:
                shapes[t["name"]] = {"http": s, "error": sb.get("errors")}
                continue
            shapes[t["name"]] = {
                "kind": node.get("kind"),
                "fields": [
                    {"name": f["name"], "type": type_ref(f.get("type"))}
                    for f in (node.get("fields") or [])
                ],
                "inputFields": [
                    {
                        "name": f["name"],
                        "type": type_ref(f.get("type")),
                        "default": f.get("defaultValue"),
                    }
                    for f in (node.get("inputFields") or [])
                ],
                "enumValues": [e["name"] for e in (node.get("enumValues") or [])],
                "interfaces": [i["name"] for i in (node.get("interfaces") or [])],
            }
        types_family[plane] = {
            "request": (
                "POST %s { __schema { types { name kind } } } then per candidate "
                'POST %s query($name:String!){ __type(name:$name){ kind fields{name type{...}} '
                "inputFields{name type{...} defaultValue} enumValues{name} interfaces{name} } }"
                % (plane, plane)
            ),
            "http": st,
            "totalTypes": len(all_types),
            "aiTypeCount": len(ai_types),
            "aiTypes": {t["name"]: t["kind"] for t in ai_types},
            "shapes": shapes,
        }
    report["types"] = types_family

    out = os.path.join(HERE, "reference-introspection-2026-12-03.json")
    json.dump(report, open(out, "w"), indent=1, sort_keys=True)
    for plane in roots:
        print(
            "%s roots total=%s aiRoots=%d"
            % (
                plane,
                roots[plane]["totals"],
                len(roots[plane]["aiRoots"]),
            )
        )
        print(
            "%s types total=%s ai=%d"
            % (plane, types_family[plane]["totalTypes"], types_family[plane]["aiTypeCount"])
        )
    print("wrote", out)


if __name__ == "__main__":
    sys.exit(main())
