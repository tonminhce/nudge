#!/usr/bin/env python3
"""Scores the CC-11/CC-12/CC-13 recount: one row per named selector, both sides, plus the un-cut class
strings and the stacking tokens. Prints equality per row rather than a single verdict, because these rows
turn on individual attributes (a handle class, a gater node, a z-index) and an aggregate score is how the
previous census hid a 3==3 behind a "5 vs 14".

usage: python3 score-recount.py <dir-containing-the-recount-json>
"""
import json
import sys

d = sys.argv[1].rstrip("/")
port = json.load(open(f"{d}/recount-cc11-port.json", encoding="utf-8"))
ref = json.load(open(f"{d}/recount-cc11-reference.json", encoding="utf-8"))

for route in port["surfaces"]:
    p, r = port["surfaces"].get(route, {}), ref["surfaces"].get(route, {})
    if not p or not r:
        print(f"route={route} MISSING_ON_ONE_SIDE port={bool(p)} ref={bool(r)}")
        continue
    print(f"=== /{route}  path_port={p.get('path')} path_ref={r.get('path')}")
    pc, rc = p.get("selectorCounts", {}), r.get("selectorCounts", {})
    print(f"{'selector':24} {'port':>5} {'ref':>5}  verdict")
    for key in pc:
        a, b = pc.get(key), rc.get(key)
        print(f"{key:24} {a!s:>5} {b!s:>5}  {'EQUAL' if a == b else 'DIFFERS'}")
    for key in ("cellDrag", "gaterAny", "sortableHandleAttr", "gripRoledescription", "recordTitleKebab"):
        print(f"  classes[{key}] port={json.dumps(p.get('selectorClasses', {}).get(key, []))[:520]}")
        print(f"  classes[{key}] ref ={json.dumps(r.get('selectorClasses', {}).get(key, []))[:520]}")
    print(f"  gater port ={json.dumps(p.get('gaterDump', []))[:600]}")
    print(f"  gater ref  ={json.dumps(r.get('gaterDump', []))[:600]}")
    print(f"  toast port ={json.dumps(p.get('toastDump', []))[:400]}")
    print(f"  toast ref  ={json.dumps(r.get('toastDump', []))[:400]}")
    print(f"  tokens port={json.dumps(p.get('cssTokens', {}))[:400]}")
    print(f"  tokens ref ={json.dumps(r.get('cssTokens', {}))[:400]}")

for side in ("port", "reference"):
    try:
        css = json.load(open(f"{d}/recount-cc11-css-{side}.json", encoding="utf-8"))
    except FileNotFoundError:
        print(f"css_{side}=NO_ARTIFACT")
        continue
    for sheet in css["stylesheets"]:
        print(f"css[{side}] {sheet['url'].rsplit('/', 1)[-1]} bytes={sheet['bytes']} "
              f"last_layer={sheet['last_layer'][:2]} 2147483647={sheet['count_2147483647']} 10002={sheet['count_10002']}")
        for sel, zs in sheet["toast_rules"][:8]:
            print(f"   rule {sel} => {zs}")
