#!/usr/bin/env python3
"""Capture reference Skill field types plus skill root signatures via introspection.

Introspection resolves on /metadata even where root execution is entitlement-gated,
so this is the measurable half of the contract. Read-only.
"""

import json
import os
import sys
import urllib.error
import urllib.request

TOKEN_FILE = "/tmp/skill-plane-ref-token.json"
OUT_DIR = os.path.dirname(os.path.abspath(__file__))
ROOTS = ["skill", "skills", "createSkill", "updateSkill", "deleteSkill",
         "activateSkill", "deactivateSkill"]


def type_str(node):
    if not node:
        return None
    kind = node.get("kind")
    name = node.get("name")
    if name:
        return name
    if kind == "NON_NULL":
        inner = type_str(node.get("ofType"))
        return "%s!" % inner if inner else None
    if kind == "LIST":
        inner = type_str(node.get("ofType"))
        return "[%s]" % inner if inner else None
    return None


def main():
    state = json.load(open(TOKEN_FILE))
    origin = state["origin"]
    token = state["token"]
    host = origin.split("://", 1)[1]
    base = "http://127.0.0.1" + host.split(".localhost", 1)[1]

    def call(plane, query):
        req = urllib.request.Request(
            base + plane,
            data=json.dumps({"query": query}).encode(),
            headers={
                "content-type": "application/json",
                "authorization": "Bearer " + token,
                "host": host,
                "origin": origin,
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as response:
                return response.status, json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            raw = error.read().decode("utf8", "replace")
            try:
                return error.code, json.loads(raw)
            except ValueError:
                return error.code, {"raw": raw[:300]}

    out = {"origin": origin}

    status, body = call(
        "/metadata",
        "query { __type(name: \"Skill\") { name description fields(includeDeprecated: true) {"
        " name description type { kind name ofType { kind name ofType { kind name } } }"
        " isDeprecated deprecationReason } } }",
    )
    out["SkillType"] = {"status": status, "body": body}

    status, body = call(
        "/metadata",
        "query { __type(name: \"CreateSkillInput\") { name inputFields { name type { kind name"
        " ofType { kind name ofType { kind name } } } defaultValue } } }",
    )
    out["CreateSkillInput"] = {"status": status, "body": body}

    status, body = call(
        "/metadata",
        "query { __type(name: \"UpdateSkillInput\") { name inputFields { name type { kind name"
        " ofType { kind name ofType { kind name } } } defaultValue } } }",
    )
    out["UpdateSkillInput"] = {"status": status, "body": body}

    root_type_name = {"queryType": "Query", "mutationType": "Mutation"}
    for kind in ["queryType", "mutationType"]:
        type_sel = (
            "type { kind name ofType { kind name ofType { kind name ofType "
            "{ kind name ofType { kind name } } } } }"
        )
        query = (
            'query { __type(name: "%s") { fields { name args { name %s defaultValue }'
            " %s isDeprecated deprecationReason } } }"
            % (root_type_name[kind], type_sel, type_sel)
        )
        status, body = call("/metadata", query)
        fields = ((body.get("data") or {}).get("__type") or {}).get("fields") or []
        selected = {}
        for root in ROOTS:
            for f in fields:
                if f.get("name") == root:
                    selected[root] = {
                        "args": [
                            {"name": a["name"], "type": type_str(a.get("type")),
                             "default": a.get("defaultValue")}
                            for a in (f.get("args") or [])
                        ],
                        "type": type_str(f.get("type")),
                        "deprecated": f.get("isDeprecated"),
                        "deprecationReason": f.get("deprecationReason"),
                    }
        out[kind] = {"status": status, "skillRoots": selected,
                     "totalFields": len(fields)}

    json.dump(out, open(os.path.join(OUT_DIR, "reference-introspection.json"), "w"),
              indent=2, sort_keys=True)

    skill_fields = (((out["SkillType"].get("body") or {}).get("data") or {}).get("__type") or {})
    print("Skill fields order:")
    for f in skill_fields.get("fields") or []:
        print("  %-14s %-22s deprecated=%s %s" % (
            f["name"], type_str(f.get("type")), f.get("isDeprecated"),
            (f.get("deprecationReason") or "")[:60]))
    for kind in ["queryType", "mutationType"]:
        print(kind, "http", out[kind]["status"], "totalFields", out[kind]["totalFields"])
        for root, shape in out[kind]["skillRoots"].items():
            print("  %s(%s) -> %s" % (root,
                  ", ".join("%s: %s" % (a["name"], a["type"]) for a in shape["args"]),
                  shape["type"]))
    for io in ["CreateSkillInput", "UpdateSkillInput"]:
        t = (((out[io].get("body") or {}).get("data") or {}).get("__type") or {})
        print(io, [(f["name"], type_str(f.get("type"))) for f in (t.get("inputFields") or [])])
    return 0


if __name__ == "__main__":
    sys.exit(main())
