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
    fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } }
  }
}
"""

for name in ("Emails", "Phones", "Links", "AvatarFiles", "RecordIdentifier", "SearchRecord"):
    status, payload = shape.call(shape.REF, "/graphql", "T", Q, {"name": name})
    node = (payload.get("data") or {}).get("__type")
    if not node:
        print("==", name, "ABSENT")
        continue
    print("==", name)
    for f in node["fields"]:
        chain = []
        t = f["type"]
        while t:
            chain.append((t.get("kind"), t.get("name")))
            t = t.get("ofType")
        print(f"   {f['name']:28s} {chain}")
