#!/usr/bin/env python3
"""Two-sided scorer for the CC-4..CC-9 semantics captures (probe-semantics.mjs).

Prints the same named fields from both artifacts side by side so a reported difference is a difference in
the pages, not in what was read. A missing half is printed as NO_ARTIFACT, never scored as equal.

usage: python3 fui-sem-score.py <port.json> <reference.json>
"""
import json
import sys


def load(p):
    try:
        with open(p, encoding="utf-8") as fh:
            return json.load(fh)
    except Exception as exc:  # noqa: BLE001
        print(f"NO_ARTIFACT {p} reason={exc}")
        return None


port, ref = load(sys.argv[1]), load(sys.argv[2])
if not (port and ref):
    sys.exit(2)
SIDES = (("port", port), ("reference", ref))


def menu(side):
    return ((side.get("menu") or {}).get("opened")) or {}


def body_of(entry):
    if not isinstance(entry, dict):
        return {}
    return entry.get("body") if isinstance(entry.get("body"), dict) else entry


print(f"== captures == port={port.get('capturedAt')} origin={port.get('origin')} theme={port.get('theme')}")
print(f"               reference={ref.get('capturedAt')} origin={ref.get('origin')} theme={ref.get('theme')}")

print("== CC-4: command-menu search input ==")
for name, side in SIDES:
    inp = menu(side).get("input") or {}
    print(f"  {name:<9} node={inp.get('d')}")
    print(f"  {name:<9} attrs={sorted((inp.get('attrs') or '').split())}")
    print(f"  {name:<9} aria={inp.get('aria')} caret={inp.get('caret')} color={inp.get('color')}")

print("== CC-4: ancestor levels (d = depth from the input) ==")
for name, side in SIDES:
    for lvl in menu(side).get("levels") or []:
        print(f"  {name:<9} L{lvl.get('depth')} <{lvl.get('d')}> pos={lvl.get('pos')} "
              f"nodes={lvl.get('n')} ariaChildren={lvl.get('ariaChildren')} "
              f"rect={lvl.get('rect')}")

print("== CC-4: candidate menu roots ==")
for name, side in SIDES:
    for key, root in (menu(side).get("roots") or {}).items():
        if not root:
            print(f"  {name:<9} root {key}: null")
            continue
        print(f"  {name:<9} root {key}: <{root.get('root')}> n={root.get('n')} roleCounts="
              f"{json.dumps(root.get('roleCounts'), sort_keys=True)}")
        for node in (root.get("ariaNodes") or [])[:16]:
            print(f"           - {node.get('d')} a={str(node.get('a'))[:66]}")

print("== CC-5: click -> url / dialog / mounted nodes ==")
for step in ("name-cell", "row-centre", "third-cell"):
    print(f"  click {step}")
    for name, side in SIDES:
        c = ((side.get("clicks") or {}).get(step)) or {}
        probe = c.get("probe") or {}
        before = body_of(c.get("before") or {})
        after = body_of(c.get("after") or {})
        ua = c.get("urlAfter") or ""
        ub = probe.get("urlBefore") or before.get("path") or ""
        print(f"    {name:<9} sel={probe.get('selector')}[{probe.get('index')}] matches="
              f"{probe.get('matches')} self={probe.get('self')} hit={probe.get('hitSelf')} "
              f"sameNode={probe.get('hitIsSameNode')}")
        print(f"    {name:<9} urlBefore={ub.split('?')[-1][:58]} urlAfter={ua.split('?')[-1][:58]} "
              f"panel={'yes' if 'panel=' in ua else 'no'}")
        print(f"    {name:<9} els {before.get('elCount')}->{after.get('elCount')} "
              f"dialogs {before.get('dialogs')}->{after.get('dialogs')} dCount={c.get('countDelta')} "
              f"newTop={(c.get('newTop') or [])[:3]}")
        print(f"    {name:<9} recordAria after={(after.get('recordAria') or [])[:6]}")

print("== CC-7: caret-color vs text color per field ==")
for name, side in SIDES:
    inp = menu(side).get("input") or {}
    print(f"  {name:<9} menu-input caret==color: {inp.get('caret') == inp.get('color')} "
          f"({inp.get('caret')})")
    for path in ("/settings/profile", "/settings/communications"):
        body = body_of((side.get("pages") or {}).get(path) or {})
        for idx, f in enumerate((body.get("inputs") or [])[:6]):
            eq = "EQ" if f.get("caret") == f.get("color") else "DIFF"
            print(f"  {name:<9} {path} in[{idx}] {f.get('d')} type={f.get('type')} {eq} "
                  f"caret={f.get('caret')} attrs={f.get('attrs')}")
        print(f"  {name:<9} {path} body-level elCount={body.get('elCount')} dialogs={body.get('dialogs')}")

print("== CC-8 / CC-9: document title and heading set ==")
for path in ("/home", "/objects/people", "/settings/communications", "/settings/profile"):
    print(f"  page {path}")
    for name, side in SIDES:
        body = body_of((side.get("pages") or {}).get(path) or {})
        if not body:
            print(f"    {name:<9} NO_PAGE_IN_CAPTURE")
            continue
        h1 = [h for h in (body.get("headings") or []) if h.startswith("H1")]
        body = {"documentTitle": body.get("documentTitle"), "path": body.get("path"),
                "elCount": body.get("elCount"), "headings": body.get("headings"), "_h1": h1}
        print(f"    {name:<9} title={body.get('documentTitle')!r} path={body.get('path')} "
              f"els={body.get('elCount')} h1={h1} headings[0:3]={(body.get('headings') or [])[:3]}")

print("== CC-6: record-index toolbar (create affordances only) ==")
NEEDLE = ("add", "new", "options", "create")
for name, side in SIDES:
    tb = side.get("toolbar") or {}
    rows = tb.get("rows") or []
    hits = [r for r in rows
            if any(n in ((r.get("text") or "") + " " + (r.get("cls") or "")).lower() for n in NEEDLE)]
    print(f"  {name:<9} path={tb.get('path')} toolbarRows={len(rows)} createAffordances={len(hits)}")
    for r in hits[:10]:
        txt = (r.get("text") or "").replace("\n", " ")[:24]
        print(f"    - <{r.get('tag')}> role={r.get('role')} text={txt!r} cls={(r.get('cls') or '')[:34]} "
              f"aria={str(r.get('aria'))[:60]} y={r.get('y')}")
