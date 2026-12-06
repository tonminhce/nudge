#!/usr/bin/env python3
"""Aligns the post-rebuild drag/focus pair, plus the pre-rebuild pair, on one printed row per surface.

The CC-11 row turns on a count (handle-marker nodes) and the CC-13 row turns on a tally, so both are read
here from the same keys of both artifacts. The pre-rebuild files are printed alongside: if the fix moved the
number, that movement is the measurement; if it did not, the served bundle is the suspect and the skew stamp
from check-served-bundle.sh decides which.
"""
import json
import os
import sys

base = sys.argv[1]
FILES = [
    ("before", "dragfocus-port.json"),
    ("after", "dragfocus2-port.json"),
    ("before-ref", "dragfocus-reference.json"),
    ("after-ref", "dragfocus2-reference.json"),
]

for label, name in FILES:
    path = os.path.join(base, name)
    if not os.path.exists(path):
        print(f"{label:11} MISSING {name}")
        continue
    d = json.load(open(path, encoding="utf-8"))
    surfaces = d.get("surfaces") or {}
    print(f"--- {label} {name} origin={d.get('origin')}")
    for route, seen in surfaces.items():
        counts = seen.get("counts", {})
        handle_total = sum(
            n for token, n in (seen.get("dragTokens") or {}).items()
            if "handle" in token or "drag" in token or "grip" in token
        )
        print(f"  {route:20} hits={counts.get('dragSelectorHits')} "
              f"grips={counts.get('grips')} focusables={counts.get('focusables')} "
              f"reachable={counts.get('focusablesReachable')} "
              f"tabindex={counts.get('explicitTabindex')} neg={counts.get('negativeTabindex')} "
              f"negReach={counts.get('negativeTabindexReachable')} "
              f"menu={counts.get('menuNodes')}/{counts.get('menuNodesReachable')}reachable "
              f"dragtoken_sum={handle_total}")
        print(f"    tabindexTally={json.dumps(seen.get('tabindexTally'), sort_keys=True)[:300]}")
        # The reachability split is the part CC-13 turns on: a node counted by querySelectorAll but blocked
        # by an ancestor [hidden]/[inert] is dead DOM, not a tab stop.
        print(f"    reachable={json.dumps(seen.get('reachableTabindexTally'), sort_keys=True)[:300]}")
        print(f"    unreachable={json.dumps(seen.get('unreachableTabindexTally'), sort_keys=True)[:300]}")
        print(f"    gate={json.dumps(seen.get('gateTally'), sort_keys=True)[:300]}")
        print(f"    searchButtons={json.dumps(seen.get('searchButtons'))[:300]}")
        gater = seen.get("gater")
        print(f"    gater={json.dumps(gater)[:220]}")
        print(f"    toast={json.dumps(seen.get('toast'))[:240]}")
        for node in (seen.get("motion") or [])[:4]:
            print(f"    motion {node.get('cls','')[:44]:44} dur={node.get('transitionDuration')} "
                  f"prop={node.get('transitionProperty')} sortable={node.get('sortable')}")
