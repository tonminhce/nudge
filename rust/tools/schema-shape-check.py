"""Check that every typename and key Nudge emits exists in the live reference metadata schema."""

import importlib.util
import json
import os

spec = importlib.util.spec_from_file_location(
    "shape",
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "shape-diff-ops.py"),
)
shape = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shape)

INTROSPECTION = """
query T($name: String!) {
  __type(name: $name) {
    name
    kind
    fields(includeDeprecated: true) {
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


def collect(value, by_type):
    if isinstance(value, list):
        for item in value:
            collect(item, by_type)
        return
    if not isinstance(value, dict):
        return
    name = value.get("__typename")
    if isinstance(name, str):
        keys = by_type.setdefault(name, set())
        keys.update(k for k in value if k != "__typename")
    for child in value.values():
        collect(child, by_type)


def schema_fields(name, endpoint):
    status, payload = shape.call(shape.REF, endpoint, "T", INTROSPECTION, {"name": name})
    node = (payload.get("data") or {}).get("__type")
    if node is None:
        return None
    if node.get("kind") != "OBJECT":
        return set()
    return {field["name"] for field in node.get("fields") or []}


def main():
    source = json.load(open(os.environ.get("SHAPE_IN", "/tmp/shape-diff-after4.json")))
    only = set(json.loads(os.environ.get("SCHEMA_CHECK_OPS", "[]")))
    report = []
    for entry in source:
        if only and entry["operation"] not in only:
            continue
        by_type = {}
        collect(entry["nudge_raw"].get("data"), by_type)
        rows = []
        for name in sorted(by_type):
            declared = schema_fields(name, entry["endpoint"])
            if declared is None:
                rows.append({"typename": name, "status": "unknown_type"})
                continue
            extra = sorted(by_type[name] - declared)
            rows.append(
                {
                    "typename": name,
                    "status": "ok" if not extra else "extra_fields",
                    "emitted": sorted(by_type[name]),
                    "extra_fields": extra,
                }
            )
        report.append({"operation": entry["operation"], "types": rows})
        print(
            entry["operation"],
            "types:",
            len(rows),
            "unknown:",
            sum(1 for r in rows if r["status"] == "unknown_type"),
            "extra:",
            sum(len(r.get("extra_fields", [])) for r in rows),
            [
                (r["typename"], r["status"], r.get("extra_fields"))
                for r in rows
                if r["status"] != "ok"
            ],
        )
    out = os.environ.get("SCHEMA_CHECK_OUT", "/tmp/shape-schema-check.json")
    json.dump(report, open(out, "w"), indent=1, sort_keys=True)


if __name__ == "__main__":
    main()
