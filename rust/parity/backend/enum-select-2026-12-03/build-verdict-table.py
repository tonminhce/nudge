"""Join the reference and port captures into the 15-field verdict table.

usage: build-verdict-table.py <reference.json> <port-before.json> <port-after.json> <out.md>
"""

import json
import sys

ref = json.load(open(sys.argv[1]))["fields"]
before = {
    (f["object"], f["field"]): f for f in json.load(open(sys.argv[2]))["fields"]
}
after = {(f["object"], f["field"]): f for f in json.load(open(sys.argv[3]))["fields"]}

rows = []
for entry in ref:
    key = (entry["object"], entry["field"])
    pre = before.get(key) or {}
    post = after.get(key) or {}
    rows.append(
        (
            "%s.%s" % key,
            entry["type_name"] or "NOT CAPTURED",
            pre.get("type_name") or "NOT CAPTURED",
            post.get("type_name") or "NOT CAPTURED",
            "YES"
            if post.get("type_chain") == entry["type_chain"]
            else "NO",
        )
    )

lines = [
    "| field | reference type | port type before | port type after | match |",
    "| --- | --- | --- | --- | --- |",
]
for row in rows:
    lines.append("| " + " | ".join(row) + " |")

closed = sum(1 for row in rows if row[4] == "YES")
lines.append("")
lines.append(
    "Chain match (type name + wrapper + leaf kind) on %d of %d fields." % (closed, len(rows))
)
lines.append("")
lines.append("Leaf kinds after the fix:")
for entry in json.load(open(sys.argv[3]))["fields"]:
    key = (entry["object"], entry["field"])
    reference = next(r for r in ref if (r["object"], r["field"]) == key)
    lines.append(
        "- %s.%s reference=%s port=%s"
        % (
            key[0],
            key[1],
            json.dumps(reference["type_chain"]),
            json.dumps(entry["type_chain"]),
        )
    )

open(sys.argv[4], "w").write("\n".join(lines) + "\n")
print("\n".join(lines[:20]))
print("closed:", closed, "of", len(rows))
