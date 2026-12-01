import json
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


def show(name):
    status, payload = shape.call(shape.REF, "/graphql", "T", Q, {"name": name})
    node = (payload.get("data") or {}).get("__type")
    if not node:
        print("==", name, status, "ABSENT", [e["message"] for e in payload.get("errors", [])][:1])
        return None
    fields = {f["name"]: chain(f["type"]) for f in node["fields"]}
    print("==", name, status, len(fields))
    for fn, ty in fields.items():
        print(f"   {fn:34s} {ty}")
    return fields


show("Person")
show("WorkspaceMember")
for t in ("Link", "Email", "Phone", "Actor", "FullName", "FileObject"):
    status, payload = shape.call(shape.REF, "/graphql", "T", Q, {"name": t})
    node = (payload.get("data") or {}).get("__type")
    print("--", t, "ABSENT" if not node else {f["name"]: (f["type"].get("name") or (f["type"].get("ofType") or {}).get("name")) for f in node["fields"]})
