#!/usr/bin/env python3
"""Enumerate the *TriggerSettings / *Trigger* type surface on one plane.

Usage: python3 /tmp/wf5-trigger-scan.py <label> <url> <host-header-or-empty> <token-file-or-empty>
Writes /tmp/wf5-<label>-trigger-scan.json and prints countable stamps. The first request is a token probe:
if it does not return a type list, nothing is written, because a dead token produces a well-formed artifact
over an empty read.
"""
import json
import sys
import urllib.request

FIELDS_QUERY = """
query TypeFields($name: String!) {
  __type(name: $name) {
    name
    kind
    fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
    inputFields { name type { kind name ofType { kind name ofType { kind name } } } }
    enumValues { name }
  }
}
"""

SCHEMA_QUERY = """
query Types { __schema { types { name kind } } }
"""


def ref_type(ref):
    """Flatten a GraphQL typeRef chain into the string a schema dump would print."""
    if not ref:
        return "?"
    if ref.get("kind") in ("NON_NULL", "LIST") and ref.get("ofType"):
        inner = ref_type(ref["ofType"])
        return "%s!" % inner if ref["kind"] == "NON_NULL" else "[%s]" % inner
    return ref.get("name") or ref_type(ref.get("ofType"))


def post(url, host, token, query, variables=None):
    body = json.dumps({"query": query, "variables": variables or {}}).encode()
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    if host:
        headers["host"] = host
    req = urllib.request.Request(url, data=body, headers=headers)
    with urllib.request.urlopen(req, timeout=90) as resp:
        return json.loads(resp.read().decode())


def main():
    label, url, host, token_file = sys.argv[1:5]
    token = json.load(open(token_file))["token"] if token_file else None

    probe = post(url, host, token, SCHEMA_QUERY)
    types = ((probe.get("data") or {}).get("__schema") or {}).get("types")
    if not types:
        print("PROBE=DEAD errors=%s" % json.dumps(probe.get("errors"))[:300])
        return 1
    print("TYPES=%d" % len(types))

    trigger_types = sorted(t["name"] for t in types if "trigger" in t["name"].lower())
    settings_types = [n for n in trigger_types if n.endswith("TriggerSettings")]
    enum_trigger = [t["name"] for t in types
                    if "trigger" in t["name"].lower() and t.get("kind") == "ENUM"]

    shapes = {}
    for name in trigger_types:
        doc = post(url, host, token, FIELDS_QUERY, {"name": name})
        shape = (doc.get("data") or {}).get("__type")
        if shape is None:
            shapes[name] = {"nullType": True, "errors": doc.get("errors")}
            continue
        shapes[name] = {
            "kind": shape.get("kind"),
            "fields": [[f["name"], ref_type(f["type"])] for f in (shape.get("fields") or [])],
            "inputFields": [[f["name"], ref_type(f["type"])] for f in (shape.get("inputFields") or [])],
            "enumValues": [v["name"] for v in (shape.get("enumValues") or [])],
        }

    out = "/tmp/wf5-%s-trigger-scan.json" % label
    with open(out, "w") as handle:
        json.dump({"url": url, "hostHeader": host, "tokenProbed": True,
                   "typeCount": len(types), "triggerTypes": trigger_types,
                   "settingsTypes": settings_types, "enumTriggerTypes": enum_trigger,
                   "shapes": shapes}, handle, indent=2, sort_keys=True)
    print("TRIGGER_TYPES=%d %s" % (len(trigger_types), ",".join(trigger_types)))
    print("SETTINGS_TYPES=%d %s" % (len(settings_types), ",".join(settings_types)))
    print("ENUM_TRIGGER_TYPES=%d %s" % (len(enum_trigger), ",".join(enum_trigger)))
    print("WROTE=%s" % out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
