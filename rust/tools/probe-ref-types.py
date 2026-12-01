import json
import sys
import importlib.util

spec = importlib.util.spec_from_file_location(
    "shape",
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/backend-ops-shape/rust/tools/shape-diff-ops.py",
)
shape = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shape)

Q = """
query T($name: String!) {
  __type(name: $name) {
    name
    kind
    fields {
      name
      type {
        kind
        name
        ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
      }
    }
  }
}
"""

def chain(t):
    out = []
    while t:
        out.append((t.get("kind"), t.get("name")))
        t = t.get("ofType")
    return out


for target, names in ((shape.REF, ["ViewFieldGroup", "ViewFilterGroup", "Object", "PageLayoutTab", "PageLayoutWidget", "PageLayout", "NavigationMenuItem", "CommandMenuItem"]),):
    for name in names:
        status, payload = shape.call(target, "/metadata", "T", Q, {"name": name})
        node = (payload.get("data") or {}).get("__type")
        print("/metadata", name, status, "FOUND" if node else "null", end="")
        if node:
            print(" fields=", {f["name"]: chain(f["type"]) for f in node["fields"]})
        else:
            print(" errors=", [e["message"] for e in payload.get("errors", [])][:1])
