"""Wrapper/hidden-state census for the drawer controls, both halves.

Reads the RAW /chat dumps (/tmp/cs2-<side>-<theme>-core/_chat-<theme>-dom.json), not the tracked
projections: a projection keeps 73 nodes, so `grep chevron artifacts/**` under-reports. Regenerate the
dumps with the `core` leg of ref-run.sh / port-run.sh.

Usage: python3 icon-wrapper.py [theme] [label ...]
"""

import json
import sys

THEME = sys.argv[1] if len(sys.argv) > 1 else "light"
LABELS = sys.argv[2:] or ["Search", "Collapse sidebar", "Edit navigation"]


def load(side):
    path = "/tmp/cs2-%s-%s-core/_chat-%s-dom.json" % (side, THEME, THEME)
    with open(path) as handle:
        return json.load(handle)["nodes"]


def report(side, nodes):
    kids = {}
    for n in nodes:
        kids.setdefault(n.get("parent"), []).append(n)
    for label in LABELS:
        hits = [
            n
            for n in nodes
            if n["tag"] == "button" and (n.get("attrs") or {}).get("aria-label") == label
        ]
        for n in hits:
            stack, hidden, svgs = [n["i"]], [], []
            while stack:
                i = stack.pop()
                for c in kids.get(i, []):
                    attrs = c.get("attrs") or {}
                    if attrs.get("aria-hidden") is not None:
                        cls = (c.get("cls") or "").split()
                        hidden.append("%s.%s=%s" % (c["tag"], cls[0] if cls else "", attrs["aria-hidden"]))
                    if c["tag"] == "svg":
                        svgs.append(
                            (
                                " ".join((c.get("cls") or "").split()[:2]),
                                c["rect"],
                                sum(1 for p in kids.get(c["i"], []) if p["tag"] == "path"),
                            )
                        )
                    stack.append(c["i"])
            print(
                "%-5s %-17s btn=%-18s %s %s"
                % (
                    side,
                    label,
                    n["rect"],
                    svgs,
                    hidden or "NO-aria-hidden-in-subtree",
                )
            )


for side in ("ref", "port"):
    report(side, load(side))
