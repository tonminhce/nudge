#!/usr/bin/env python3
"""Field-level read of the carriers the trigger-settings names sit on, one plane at a time.

Usage: python3 /tmp/wf5-carrier-fields.py <label> <url> <host-header-or-empty> <token-file>
Prints, for each carrier type the 2026-11-30 wire capture mentions, whether the type is published on that
plane and which of its field names contain "Trigger". Writes /tmp/wf5-<label>-carriers.json.
"""
import json
import sys
import urllib.request

QUERY = """
query Carrier($name: String!) {
  __type(name: $name) {
    name
    kind
    fields { name type { kind name ofType { kind name } } }
  }
}
"""

CARRIERS = ["LogicFunction", "WorkflowVersion", "Workflow", "WorkflowTriggerVersion",
            "WorkflowRun", "WorkflowStep", "WorkflowAction"]


def ref_type(ref):
    if not ref:
        return "?"
    if ref.get("kind") == "NON_NULL" and ref.get("ofType"):
        return ref_type(ref["ofType"]) + "!"
    if ref.get("kind") == "LIST" and ref.get("ofType"):
        return "[%s]" % ref_type(ref["ofType"])
    return ref.get("name") or "?"


def post(url, host, token, name):
    body = json.dumps({"query": QUERY, "variables": {"name": name}}).encode()
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    req = urllib.request.Request(url, data=body, headers=headers)
    with urllib.request.urlopen(req, timeout=90) as resp:
        return json.loads(resp.read().decode())


def main():
    label, url, host, token_file = sys.argv[1:5]
    token = json.load(open(token_file))["token"]
    out = {}
    for name in CARRIERS:
        doc = post(url, host, token, name)
        shape = (doc.get("data") or {}).get("__type")
        if shape is None:
            out[name] = {"published": False, "errors": (doc.get("errors") or [{}])[0].get("message")}
            print("%-26s published=NO" % name)
            continue
        fields = [f["name"] for f in (shape.get("fields") or [])]
        trig = [f for f in fields if "trigger" in f.lower()]
        out[name] = {"published": True, "kind": shape.get("kind"), "fieldCount": len(fields),
                     "fields": fields, "triggerFields": trig}
        print("%-26s published=YES kind=%-6s fields=%-3d triggerFields=%s" % (
            name, shape.get("kind"), len(fields), ",".join(trig) or "NONE"))
    with open("/tmp/wf5-%s-carriers.json" % label, "w") as handle:
        json.dump({"url": url, "carriers": out}, handle, indent=2, sort_keys=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
