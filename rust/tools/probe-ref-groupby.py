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
    possibleTypes { name }
    fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
  }
}
"""

for name in ("PageInfo", "MessageGroupByConnection", "CompanyGroupByConnection", "PersonGroupByEdge", "CompanyGroupBy", "SearchResultConnection", "SearchRecord", "CompanyGroupByConnectionEdge"):
    status, payload = shape.call(shape.REF, "/graphql", "T", Q, {"name": name})
    node = (payload.get("data") or {}).get("__type")
    if not node:
        print("==", name, "ABSENT")
        continue

    def chain(t):
        out = []
        while t:
            out.append((t.get("kind"), t.get("name")))
            t = t.get("ofType")
        return out

    print("==", name, node.get("kind"), {f["name"]: chain(f["type"]) for f in (node["fields"] or [])})
