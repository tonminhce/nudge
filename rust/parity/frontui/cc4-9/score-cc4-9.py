#!/usr/bin/env python3
"""Scores the CC-5..CC-9 pair side by side.

The census rows this replaces were each stated as a single scalar ("port title empty", "reference has no Add
New button", "port caret rgb(0,0,0)"), and every one of those scalars came from a different sample on each
side. This prints, for each step, the SAME named fields from both artifacts, so a difference is a difference
in the page and not in what was read. A missing half is printed as NO_ARTIFACT rather than scored.

usage: python3 score-cc4-9.py <dir>
"""
import json
import os
import sys

d = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))


def load(name):
    p = os.path.join(d, name)
    if not os.path.exists(p):
        return None
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


port, ref = load("cc49-port.json"), load("cc49-reference.json")
if not port or not ref:
    print(f"port={'ok' if port else 'NO_ARTIFACT'} reference={'ok' if ref else 'NO_ARTIFACT'}")

SCALARS = [
    ("CC-8 title", lambda s: repr(s.get("title"))),
    ("CC-8 <title> text", lambda s: repr(s.get("titleTagText"))),
    ("path", lambda s: s.get("path")),
    ("CC-7 caret[0]", lambda s: (s.get("caret") or [{}])[0].get("caretColor")),
    ("CC-7 color[0]", lambda s: (s.get("caret") or [{}])[0].get("color")),
    ("CC-6 class hits", lambda s: len(s.get("classHits") or [])),
    ("CC-6 text hits", lambda s: len(s.get("textHits") or [])),
    ("CC-6 testid hits", lambda s: len(s.get("testidHits") or [])),
    ("CC-5 dialogs", lambda s: (s.get("counts") or {}).get("dialogs")),
    ("CC-5 panels", lambda s: len(s.get("panels") or [])),
    ("rows", lambda s: (s.get("counts") or {}).get("rows")),
    ("cells", lambda s: (s.get("counts") or {}).get("cells")),
    ("settings links", lambda s: (s.get("counts") or {}).get("settingsLinks")),
    ("headings", lambda s: len(s.get("headings") or [])),
    ("body text len", lambda s: (s.get("counts") or {}).get("bodyTextLength")),
]


def get(side, step):
    art = {"port": port, "ref": ref}[side]
    if not art:
        return None
    return (art.get("steps") or {}).get(step)


steps = []
for art in (port, ref):
    for step in ((art or {}).get("steps") or {}):
        if step not in steps and step != "rowClick":
            steps.append(step)

for step in steps:
    print(f"\n=== {step} ===")
    print(f"{'field':22} {'port':38} {'reference':38} verdict")
    for label, fn in SCALARS:
        vals = {}
        for side in ("port", "ref"):
            s = get(side, step)
            if s is None:
                vals[side] = "NO_ARTIFACT"
            elif "error" in s:
                vals[side] = f"ERROR:{s['error'][:24]}"
            else:
                try:
                    vals[side] = str(fn(s))[:38]
                except Exception as exc:  # a field one surface lacks is a fact, not a crash
                    vals[side] = f"MISSING({exc.__class__.__name__})"
        verdict = "EQUAL" if vals["port"] == vals["ref"] else "DIFFERS"
        if step not in ("home", "people-before-click", "people-after-click", "settings-communications",
                        "settings-emails", "settings-zz-not-a-section", "settings-profile"):
            verdict += " (step not scored for this row)"
        print(f"{label:22} {vals['port']:38} {vals['ref']:38} {verdict}")

print("\n=== CC-5 the row click ===")
for side, art in (("port", port), ("reference", ref)):
    if not art:
        print(f"  {side}: NO_ARTIFACT")
        continue
    rc = (art.get("steps") or {}).get("rowClick") or {}
    tgt = rc.get("target") or {}
    print(f"  {side}: clicked={rc.get('clicked')} target_tag={tgt.get('tag')} target_cls={str(tgt.get('cls'))[:60]!r}")
    print(f"    before={rc.get('beforeUrl')}")
    print(f"    after ={rc.get('afterUrl')}")
    after = (art.get("steps") or {}).get("people-after-click") or {}
    panels = after.get("panels") or []
    print(f"    panels after click: n={len(panels)} " + json.dumps([{"tag": p.get("tag"), "role": p.get("role"), "aria": p.get("aria"), "cls": str(p.get("cls"))[:40], "visible": p.get("visible")} for p in panels[:4]], ensure_ascii=False))

print("\n=== CC-6 create affordances, un-cut ===")
for side, art in (("port", port), ("reference", ref)):
    if not art:
        print(f"  {side}: NO_ARTIFACT")
        continue
    for step in ("people-before-click",):
        s = (art.get("steps") or {}).get(step) or {}
        for key in ("classHits", "textHits", "testidHits"):
            for hit in (s.get(key) or [])[:6]:
                print(f"  {side:9} {step} {key:9} tag={hit.get('tag')} cls={str(hit.get('cls'))[:50]!r} aria={hit.get('aria')!r} text={str(hit.get('text'))[:34]!r}")

print("\n=== CC-7 caret, every input ===")
for side, art in (("port", port), ("reference", ref)):
    if not art:
        print(f"  {side}: NO_ARTIFACT")
        continue
    s = (art.get("steps") or {}).get("people-before-click") or {}
    for c in (s.get("caret") or [])[:8]:
        print(f"  {side:9} {str(c.get('tag')):8} type={str(c.get('type')):10} cls={str(c.get('cls'))[:34]!r:38} caret={c.get('caretColor')!r} color={c.get('color')!r}")

print("\n=== CC-9 what each settings route renders ===")
for step in ("settings-communications", "settings-emails", "settings-zz-not-a-section", "settings-profile"):
    for side, art in (("port", port), ("reference", ref)):
        if not art:
            continue
        s = (art.get("steps") or {}).get(step) or {}
        if not s:
            print(f"  {side:9} {step}: NO_STEP")
            continue
        heads = [str(h.get("text"))[:26] for h in (s.get("headings") or [])[:4]]
        nav_cur = [n.get("href") for n in (s.get("navItems") or []) if n.get("current") or n.get("selected")]
        print(f"  {side:9} {step:26} path={str(s.get('path')):28} title={str(s.get('title'))[:22]!r} heads={heads} nav_current={nav_cur}")
