"""Compact per-surface pair index: the residual delta count for each two-sided surface.

Reads the reports pair-diff.sh writes to /tmp/cs2-pairs (the full delta lists stay outside the repo)
and emits one row per surface x theme: the comparator's delta_count and by_kind split, the node counts
it aligned, and the pixel differ's counts at both tolerances.

Usage: python3 pair-index.py [out.json]
"""

import glob
import json
import os
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else "/tmp/cs2-pairs/index.json"
TOP_PER_KIND = 4


def top(deltas):
    per = {}
    for d in deltas:
        k = d["kind"]
        if per.setdefault(k, 0) < TOP_PER_KIND:
            per[k] += 1
            yield {
                "kind": k,
                "index": d.get("index"),
                "tag": d.get("reference") or d.get("port"),
                "property": d.get("property") or d.get("attribute"),
                "reference": d.get("reference_value"),
                "port": d.get("port_value"),
                "detail": d.get("detail"),
            }


rows = []
for path in sorted(glob.glob("/tmp/cs2-pairs/*.json")):
    if path.endswith("-pixel.json") or os.path.basename(path) == "index.json":
        continue
    name = os.path.basename(path)[: -len(".json")]
    report = json.load(open(path))
    pix_path = "/tmp/cs2-pairs/%s-pixel.json" % name
    pix = {}
    if os.path.exists(pix_path):
        raw = open(pix_path).read()
        start = raw.find("{")
        if start >= 0:
            try:
                p = json.loads(raw[start:])
                pix = {
                    "sameSize": p.get("sameSize"),
                    "width": p.get("width"),
                    "differentPixels": p.get("differentPixels"),
                    "differentRatio": p.get("differentRatio"),
                }
            except json.JSONDecodeError:
                pix = {"unreadable": raw[:120]}
    rows.append(
        {
            "surface": name.rsplit("-", 1)[0],
            "theme": name.rsplit("-", 1)[1],
            "referenceNodes": report["reference_nodes"],
            "portNodes": report["port_nodes"],
            "deltaCount": report["delta_count"],
            "byKind": report["by_kind"],
            "pixel": pix,
            "topDeltas": list(top(report["deltas"])),
        }
    )

payload = {
    "instrument": "rust/parity/chat/compare-chat-dom.py + rust/tools/compare-objects-plane-pixels.py",
    "tolerances": {"geometryPx": 0.6, "colourChannel": 2.0, "colourSpace": "display-p3 normalised to sRGB"},
    "surfaces": rows,
    "totals": {
        "legs": len(rows),
        "deltaCount": sum(r["deltaCount"] for r in rows),
    },
}
json.dump(payload, open(OUT, "w"), indent=1, ensure_ascii=False)
print("PAIR_INDEX_LEGS=%d" % len(rows), "TOTAL_DELTA=%d" % payload["totals"]["deltaCount"])
for r in rows:
    print(
        "%-19s %-5s nodes=%4s/%-4s delta=%4d %-52s pix=%s"
        % (
            r["surface"],
            r["theme"],
            r["referenceNodes"],
            r["portNodes"],
            r["deltaCount"],
            json.dumps(r["byKind"], sort_keys=True),
            r["pixel"].get("differentPixels", "-"),
        )
    )
