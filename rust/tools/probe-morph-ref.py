import json
import sys
import importlib.util

spec = importlib.util.spec_from_file_location(
    "shape",
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/backend-ops-shape/rust/tools/shape-diff-ops.py",
)
shape = importlib.util.module_from_spec(spec)
spec.loader.exec_module(shape)

doc = shape.DOCS["ObjectMetadataItems"]
status, payload = shape.call(
    shape.REF, doc["endpoint"], "ObjectMetadataItems", doc["query"], doc.get("variables", {})
)
nodes = [e["node"] for e in payload["data"]["objects"]["edges"]]
obj = next(n for n in nodes if n["namePlural"] == "timelineActivities")
for f in obj["fieldsList"]:
    mrs = f.get("morphRelations") or []
    print(
        f['name'],
        f['type'],
        "morphId=", f.get("morphId"),
        "id=", f["id"][:8],
        "rel=", (f.get("relation") or {}).get("type"),
        "morphRel_n=", len(mrs),
        "morphRel_srcnames=", sorted({m["sourceFieldMetadata"]["name"] for m in mrs}),
        "morphRel_srcids=", [m["sourceFieldMetadata"]["id"][:8] for m in mrs][:4],
        "targets=", [m["targetObjectMetadata"]["nameSingular"] for m in mrs][:4],
    )
