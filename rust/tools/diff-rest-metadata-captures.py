#!/usr/bin/env python3
"""Compare the two metadata REST captures row-for-row.

Usage: python3 rust/tools/diff-rest-metadata-captures.py [ref-dir] [port-dir] [out-file]

Reads only the stored artifacts. Reports envelope key order, the first row's field
order and the item field order per entity.
"""

import json
import os
import sys

REF = sys.argv[1] if len(sys.argv) > 1 else "rust/parity/backend/rest-metadata-crud-2026-12-03/reference"
PORT = sys.argv[2] if len(sys.argv) > 2 else "rust/parity/backend/rest-metadata-crud-2026-12-03/port"
OUT = sys.argv[3] if len(sys.argv) > 3 else "rust/parity/backend/rest-metadata-crud-2026-12-03/dto-diff.txt"

ENTITIES = [
    "objects",
    "fields",
    "views",
    "viewFields",
    "viewFilters",
    "viewFilterGroups",
    "viewGroups",
    "viewSorts",
    "pageLayouts",
    "pageLayoutTabs",
    "pageLayoutWidgets",
    "webhooks",
    "apiKeys",
]


def load(directory, name):
    path = os.path.join(directory, name)
    if not os.path.exists(path):
        return None
    raw = open(path, "rb").read()
    if not raw:
        return "empty"
    try:
        return json.loads(raw)
    except Exception:
        return "unreadable:" + raw[:60].decode("utf8", "replace")


def rows(parsed):
    if isinstance(parsed, list):
        return parsed
    if not isinstance(parsed, dict):
        return []
    data = parsed.get("data")
    if isinstance(data, dict):
        for value in data.values():
            return value if isinstance(value, list) else []
    return data if isinstance(data, list) else []


def envelope(parsed):
    if isinstance(parsed, list):
        return "bare-array"
    if isinstance(parsed, dict):
        return ",".join(parsed.keys())
    return str(parsed)


def keys(parsed):
    if isinstance(parsed, dict):
        return list(parsed.keys())
    return []


def report(lines, label, ref, port):
    if ref == port:
        lines.append(f"  {label}: identical {json.dumps(ref)}")
        return 0
    lines.append(f"  {label}: DIFF")
    lines.append(f"    ref  {json.dumps(ref)}")
    lines.append(f"    port {json.dumps(port)}")
    return 1


def main():
    lines = []
    deltas = 0
    checked = 0

    for entity in ENTITIES:
        lines.append(f"## {entity}")
        for kind, name in (("collection", entity + ".collection.json"), ("item", entity + ".item.json")):
            ref = load(REF, name)
            port = load(PORT, name)
            if ref is None or port is None:
                lines.append(f"  {kind}: one side not captured")
                continue
            checked += 1
            if kind == "collection":
                deltas += report(lines, "envelope", envelope(ref), envelope(port))
                ref_rows = rows(ref)
                port_rows = rows(port)
                lines.append(f"  rows: ref={len(ref_rows)} port={len(port_rows)}")
                if ref_rows and port_rows:
                    deltas += report(lines, "row keys", keys(ref_rows[0]), keys(port_rows[0]))
            else:
                deltas += report(lines, "item keys", keys(ref), keys(port))

    lines.append("")
    lines.append(f"surfaces compared: {checked}, key-order deltas: {deltas}")
    text = "\n".join(lines) + "\n"
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    open(OUT, "w").write(text)
    print(text)


if __name__ == "__main__":
    main()
