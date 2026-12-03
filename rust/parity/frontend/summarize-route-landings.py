#!/usr/bin/env python3
import json
import os
import sys

here = os.path.dirname(os.path.abspath(__file__))
root = os.path.join(here, sys.argv[1] if len(sys.argv) > 1 else "utility")
mode = sys.argv[2] if len(sys.argv) > 2 else "reference"

landings = {}
for name in sorted(os.listdir(root)):
    if not name.startswith(f"{mode}-") or not name.endswith("-dom.json"):
        continue
    key = name[len(mode) + 1 : -len("-dom.json")]
    if key.startswith("before-"):
        continue
    with open(os.path.join(root, name)) as handle:
        capture = json.load(handle)
    landings[key] = {
        "url": capture.get("url"),
        "nodes": len(capture.get("structure") or []),
        "title": capture.get("title"),
    }

out = os.path.join(root, f"{mode}-routes.json")
with open(out, "w") as handle:
    json.dump(landings, handle, indent=1, sort_keys=True)
    handle.write("\n")
print(f"{out}: {len(landings)} routes")
