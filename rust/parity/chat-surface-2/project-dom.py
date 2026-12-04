#!/usr/bin/env python3
"""Project a raw capture DOM dump down to the parts the parity notes cite.

Usage: project-dom.py <dump.json> <out.json> [depth-after-main]

The raw dumps reach 11 MB for the Tools tab; the projection keeps the subtree
under [data-page-surface="main"], every aria-labelled node elsewhere on the
page, and every node carrying a running CSS animation.
"""
import json
import sys

def main() -> int:
    src, dst = sys.argv[1], sys.argv[2]
    cap = int(sys.argv[3]) if len(sys.argv) > 3 else 14
    dump = json.load(open(src))
    nodes = dump.get("nodes", [])
    main_depth = None
    keep = []
    for node in nodes:
        attrs = node.get("attrs") or {}
        style = node.get("style") or {}
        if main_depth is None and attrs.get("data-page-surface") == "main":
            main_depth = node.get("depth", 0)
        inside_main = main_depth is not None and node.get("depth", 0) >= main_depth
        in_main_budget = inside_main and (node.get("depth", 0) - main_depth) <= cap
        labelled = any(k.startswith("aria-") or k == "data-testid" for k in attrs)
        animated = style.get("animationName") not in (None, "none")
        if in_main_budget or labelled or animated:
            keep.append(node)
    out = {
        "source": src,
        "url": dump.get("url"),
        "pathname": dump.get("pathname"),
        "search": dump.get("search"),
        "hash": dump.get("hash"),
        "title": dump.get("title"),
        "rootScheme": dump.get("rootScheme"),
        "bodyBg": dump.get("bodyBg"),
        "nodeCount": dump.get("nodeCount"),
        "visibleCount": dump.get("visibleCount"),
        "skeletonCount": dump.get("skeletonCount"),
        "mainRootDepth": main_depth,
        "keptNodes": len(keep),
        "localStorage": dump.get("localStorage"),
        "nodes": keep,
    }
    json.dump(out, open(dst, "w"), indent=1)
    print(f"{src} -> {dst}: {len(nodes)} nodes -> {len(keep)} kept")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
