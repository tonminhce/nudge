#!/usr/bin/env python3
"""Map each reference field type to the objects that carry it (from the live /metadata capture)."""
import json

doc = json.load(open("/tmp/fr/ref-objects-live.json"))
conn = doc["payload"]["data"]["objects"]
nodes = [e["node"] for e in conn["edges"] if e.get("node")]

types = {}
for node in nodes:
    for fld in node.get("fieldsList") or []:
        if fld.get("isActive") is False:
            continue
        types.setdefault(fld["type"], []).append((node["namePlural"], fld["name"], fld["label"]))

print(f"objects={len(nodes)} types={len(types)}")
for name in sorted(types):
    owners = types[name]
    plurals = sorted({o[0] for o in owners})
    print(f"\n{name}: {len(owners)} fields over {len(plurals)} objects")
    print(f"  objects: {', '.join(plurals[:14])}{' ...' if len(plurals) > 14 else ''}")
    sample = next((o for o in owners if o[0] in ('people', 'companies')), owners[0])
    print(f"  example: {sample[0]}.{sample[1]} ({sample[2]})")
