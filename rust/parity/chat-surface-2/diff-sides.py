#!/usr/bin/env python3
"""Two-sided diff for the chat-surface pair: reference dumps vs port dumps.

Usage:
  python3 diff-sides.py [label ...]        # labels default to: core named bar
  THEME_PAIRS="light dark" python3 diff-sides.py core

Reads /tmp/cs2-ref-<theme>-<label>/ and /tmp/cs2-port-<theme>-<label>/ (the raw dumps
capture-ai-ref.mjs writes, one instrument, side=reference and side=port). It only prints
numbers both sides actually produced: a leg with a missing file or a route present on one
side is reported as such instead of being scored.

REF_LABEL overrides the reference directory label for a theme (used for core -> core2,
where the reference's tracked re-run replaced the ordinal index pass).
"""

import glob
import json
import os
import sys

STYLE_KEYS = [
    "color", "backgroundColor", "borderRadius", "fontSize", "fontWeight", "minHeight",
    "width", "height", "transitionProperty", "transitionDuration", "animationName",
    "animationDuration", "cursor", "opacity", "boxShadow", "outlineWidth", "gap", "paddingLeft",
]

LABELS = (sys.argv[1:] or ["core", "named", "bar"])
THEMES = os.environ.get("THEME_PAIRS", "light dark").split()
REF_LABEL = dict(p.split("=", 1) for p in os.environ.get("REF_LABEL", "").split() if "=" in p)


def load(path):
    if not os.path.exists(path):
        return None
    with open(path) as handle:
        return json.load(handle)


def first(pattern):
    hits = sorted(glob.glob(pattern))
    return load(hits[0]) if hits else None


def side_dir(side, theme, label):
    ref_label = REF_LABEL.get(f"{theme}:{label}", label)
    base = "/tmp"
    name = "cs2-ref" if side == "ref" else "cs2-port"
    if side == "ref":
        cand = f"{base}/{name}-{theme}-{ref_label}"
        if os.path.isdir(cand):
            return cand
    return f"{base}/{name}-{theme}-{label}"


def routes_of(summary):
    if not summary:
        return {}
    routes = summary.get("routes") or {}
    if isinstance(routes, list):
        return {r.get("requested"): r for r in routes}
    return routes


def style_delta(a, b, keys=STYLE_KEYS):
    out = []
    for key in keys:
        x = (a or {}).get(key)
        y = (b or {}).get(key)
        if x != y:
            out.append(f"{key}:{x}->{y}")
    return out


def rect_delta(a, b, tol=0.5):
    if not a or not b or len(a) != len(b):
        return f"rect:{a}->{b}"
    parts = []
    for i, name in enumerate(("x", "y", "w", "h")):
        if abs(float(a[i]) - float(b[i])) > tol:
            parts.append(f"{name}:{a[i]}->{b[i]}")
    return " ".join(parts)


def diff_summary(theme, label):
    ref = load(f"{side_dir('ref', theme, label)}/summary-{theme}-{REF_LABEL.get(f'{theme}:{label}', label)}.json")
    port = load(f"{side_dir('port', theme, label)}/summary-{theme}-{label}.json")
    if not ref or not port:
        print(f"[summary {theme}/{label}] MISSING side: ref={bool(ref)} port={bool(port)}")
        return
    rr, pr = routes_of(ref), routes_of(port)
    print(f"[summary {theme}/{label}] ref routes {len(rr)} port routes {len(pr)}")
    for key in sorted(set(rr) | set(pr), key=str):
        a, b = rr.get(key), pr.get(key)
        if not a or not b:
            print(f"  {key}: ONE-SIDED ref={bool(a)} port={bool(b)}")
            continue
        cells = []
        for field in ("landedPath", "nodeCount", "visibleCount", "skeletonCount"):
            x, y = a.get(field), b.get(field)
            if field.endswith("Count"):
                cells.append(f"{field} {x}/{y}{'=' if x == y else '+' + str(y - x) if (y or 0) > (x or 0) else '-' + str((x or 0) - (y or 0))}")
            elif x != y:
                cells.append(f"{field} {x}->{y}")
        deltas = []
        if len(a.get("textHead") or "") != len(b.get("textHead") or ""):
            deltas.append(f"textHead len {len(a.get('textHead') or '')}->{len(b.get('textHead') or '')}")
        if (a.get("textHead") or "")[:120] != (b.get("textHead") or "")[:120]:
            deltas.append("textHead head differs")
        for field in ("stateDeltas", "stateTargets", "transitions", "loadingSamples"):
            x, y = len(a.get(field) or []), len(b.get(field) or [])
            if x != y:
                deltas.append(f"{field} {x}->{y}")
        if bool((a.get("typing") or {}).get("editor")) != bool((b.get("typing") or {}).get("editor")):
            deltas.append("typing.editor differs")
        print(f"  {key}: " + " ".join(cells) + ((" | " + "; ".join(deltas)) if deltas else ""))


def diff_wire(theme, label):
    for slug in ("_chat", "_agents", "_settings_ai", "_inbox"):
        ref = first(f"{side_dir('ref', theme, label)}/{slug}-wire-{theme}.json")
        port = first(f"{side_dir('port', theme, label)}/{slug}-wire-{theme}.json")
        if not ref or not port:
            continue
        def ops(doc, key):
            return sorted({(o.get("operationName") or "?") for o in doc.get(key) or [] if o.get("operationName")})
        rq, pq = ops(ref, "wire"), ops(port, "wire")
        only_ref = sorted(set(rq) - set(pq))
        only_port = sorted(set(pq) - set(rq))
        bq = sorted({(o.get("operationName") or "?") for o in ref.get("blocked") or []}) , sorted({(o.get("operationName") or "?") for o in port.get("blocked") or []})
        print(f"[wire {theme}/{label} {slug}] ref_ops {len(rq)} port_ops {len(pq)} "
              f"ref_blocked_ops {len(bq[0])} port_blocked_ops {len(bq[1])} "
              f"ref_blocked_total {len(ref.get('blocked') or [])} port_blocked_total {len(port.get('blocked') or [])}")
        if only_ref:
            print(f"  ops only on ref: {only_ref}")
        if only_port:
            print(f"  ops only on port: {only_port}")


def diff_targets(theme, label):
    for slug in ("_chat", "_settings_ai"):
        ref = first(f"{side_dir('ref', theme, label)}/{slug}-targets-{theme}.json")
        port = first(f"{side_dir('port', theme, label)}/{slug}-targets-{theme}.json")
        if not ref or not port:
            print(f"[targets {theme}/{label} {slug}] MISSING side: ref={bool(ref)} port={bool(port)}")
            continue
        print(f"[targets {theme}/{label} {slug}] ref pool {len(ref)} port pool {len(port)}")
        for i in range(min(len(ref), len(port))):
            a, b = ref[i], port[i]
            notes = []
            if (a.get("label") or "") != (b.get("label") or ""):
                notes.append(f"label {a.get('label')!r}->{b.get('label')!r}")
            if a.get("tag") != b.get("tag"):
                notes.append(f"tag {a.get('tag')}->{b.get('tag')}")
            for field in ("w", "h", "x", "y"):
                if a.get(field) != b.get(field):
                    notes.append(f"{field} {a.get(field)}->{b.get(field)}")
            if notes:
                print(f"  #{i}: " + "; ".join(notes))


def diff_named(theme, label):
    for slug in ("_chat", "_chat_00000000_0000_4000_8000_000000000000", "_settings_ai_mcp"):
        ref = first(f"{side_dir('ref', theme, label)}/{slug}-named-{theme}.json")
        port = first(f"{side_dir('port', theme, label)}/{slug}-named-{theme}.json")
        if not ref or not port:
            print(f"[named {theme}/{label} {slug}] MISSING side: ref={bool(ref)} port={bool(port)}")
            continue
        by = lambda rows: {r.get("name"): r for r in rows}
        ra, pa = by(ref), by(port)
        missing = sorted(set(ra) - set(pa))
        extra = sorted(set(pa) - set(ra))
        print(f"[named {theme}/{label} {slug}] ref {len(ra)} port {len(pa)} "
              f"ref_found {sum(1 for r in ra.values() if r.get('found'))} "
              f"port_found {sum(1 for r in pa.values() if r.get('found'))}"
              + (f" only_ref={missing}" if missing else "") + (f" only_port={extra}" if extra else ""))
        for name in sorted(ra):
            a, b = ra.get(name), pa.get(name)
            if not b:
                continue
            if bool(a.get("found")) != bool(b.get("found")):
                print(f"  {name}: found ref={a.get('found')} port={b.get('found')}")
                continue
            if not a.get("found"):
                continue
            notes = []
            if rect_delta(a.get("rect"), b.get("rect")):
                notes.append(rect_delta(a.get("rect"), b.get("rect")))
            idle_a = ((a.get("states") or {}).get("idle") or {})
            idle_b = ((b.get("states") or {}).get("idle") or {})
            if idle_a.get("cls") != idle_b.get("cls"):
                notes.append(f"cls {idle_a.get('cls')!r}->{idle_b.get('cls')!r}")
            if idle_a.get("label") != idle_b.get("label"):
                notes.append(f"label {idle_a.get('label')!r}->{idle_b.get('label')!r}")
            if idle_a.get("disabled") != idle_b.get("disabled"):
                notes.append(f"disabled {idle_a.get('disabled')}->{idle_b.get('disabled')}")
            sd = style_delta(idle_a.get("style"), idle_b.get("style"))
            notes += sd
            changed_a = bool(a.get("changed"))
            changed_b = bool(b.get("changed"))
            if changed_a != changed_b:
                notes.append(f"changed {changed_a}->{changed_b}")
            if notes:
                print(f"  {name}: " + "; ".join(str(n) for n in notes[:9]))


def diff_keyframes(theme, label):
    ref = first(f"{side_dir('ref', theme, label)}/*-keyframes-{theme}.json")
    port = first(f"{side_dir('port', theme, label)}/*-keyframes-{theme}.json")
    if not ref or not port:
        print(f"[keyframes {theme}/{label}] MISSING side: ref={bool(ref)} port={bool(port)}")
        return
    print(f"[keyframes {theme}/{label}] ref rules {ref.get('keyframeRulesTotal')} "
          f"port rules {port.get('keyframeRulesTotal')} "
          f"ref animating {len(ref.get('animatingNow') or [])} port animating {len(port.get('animatingNow') or [])}")
    for side, doc in (("ref", ref), ("port", port)):
        names = sorted({r.get("name") for r in doc.get("wantedRules") or []})
        print(f"  {side} wanted: {names}")
    for side, doc in (("ref", ref), ("port", port)):
        anim = [(a.get("name"), a.get("dur"), (a.get("cls") or "")[:34]) for a in doc.get("animatingNow") or []]
        print(f"  {side} animatingNow: {anim}")


def diff_bar(theme, label):
    ref = load(f"{side_dir('ref', theme, label)}/tabs-{theme}.json")
    port = load(f"{side_dir('port', theme, label)}/tabs-{theme}.json")
    if not ref or not port:
        print(f"[tabbar {theme}/{label}] MISSING side: ref={bool(ref)} port={bool(port)}")
        return
    for side, doc in (("ref", ref), ("port", port)):
        recs = doc.get("tabRecords") or []
        for rec in recs:
            tabs = rec.get("tabs") or []
            names = [(t.get("label"), bool(t.get("active"))) for t in tabs]
            print(f"  [{side}] via={rec.get('via')} path={rec.get('path')} nodes={rec.get('nodes')} "
                  f"mainNodes={rec.get('mainNodes')} tabs={len(tabs)} {names[:9]}")
    rh = load(f"{side_dir('ref', theme, label)}/tab-hover-{theme}.json")
    ph = load(f"{side_dir('port', theme, label)}/tab-hover-{theme}.json")
    if rh and ph:
        print(f"[tab-hover {theme}/{label}] ref rows {len(rh)} changed {sum(1 for r in rh if r.get('delta'))} "
              f"port rows {len(ph)} changed {sum(1 for r in ph if r.get('delta'))}")
    elif rh or ph:
        print(f"[tab-hover {theme}/{label}] ONE-SIDED ref={bool(rh)} port={bool(ph)}")


def ctrl_key(rec):
    return (rec.get("label") or "", (rec.get("cls") or "")[:40], tuple((rec.get("attrs") or {}).get("aria-label") or ""))


def diff_typing(theme, label):
    for slug in ("_chat", "_chat_00000000_0000_4000_8000_000000000000"):
        ref = load(f"{side_dir('ref', theme, label)}/{slug}-typing-{theme}.json")
        port = load(f"{side_dir('port', theme, label)}/{slug}-typing-{theme}.json")
        if not ref and not port:
            continue
        print(f"[typing {theme}/{label}] {slug}")
        for side, doc in (("ref", ref), ("port", port)):
            if not doc:
                print(f"  {side}: MISSING")
                continue
            ed = doc.get("editor")
            if ed:
                print(f"  {side} editor: tag={ed.get('tag')} cls={(ed.get('cls') or '')[:46]} "
                      f"rect={ed.get('rect')} text={json.dumps(ed.get('text'))[:40]} "
                      f"fs={ed.get('fontSize')} lh={ed.get('lineHeight')} mh={ed.get('minHeight')} "
                      f"color={ed.get('color')}")
            else:
                print(f"  {side} editor: None (no contenteditable resolved on this page)")
            before, after = doc.get("before") or [], doc.get("after") or []
            bmap = {ctrl_key(r): r for r in before}
            amap = {ctrl_key(r): r for r in after}
            flips = []
            for k in sorted(set(bmap) & set(amap), key=str):
                a, b = bmap[k], amap[k]
                delta = []
                if bool(a.get("disabled")) != bool(b.get("disabled")):
                    delta.append(f"disabled {a.get('disabled')}->{b.get('disabled')}")
                if a.get("opacity") != b.get("opacity"):
                    delta.append(f"opacity {a.get('opacity')}->{b.get('opacity')}")
                if a.get("cursor") != b.get("cursor"):
                    delta.append(f"cursor {a.get('cursor')}->{b.get('cursor')}")
                if a.get("bg") != b.get("bg"):
                    delta.append("bg")
                if a.get("color") != b.get("color"):
                    delta.append("color")
                if a.get("rect") != b.get("rect"):
                    delta.append(f"rect {a.get('rect')}->{b.get('rect')}")
                if delta:
                    flips.append(((k[0] or k[1])[:20], ",".join(delta)))
            print(f"  {side} controls {len(before)}->{len(after)} changed={len(flips)}")
            for name, d in flips[:10]:
                print(f"    {name}: {d}")


for theme in THEMES:
    for label in LABELS:
        if label in ("core", "core2", "hash"):
            diff_summary(theme, label)
            diff_wire(theme, label)
            diff_targets(theme, label)
        if label == "named":
            diff_named(theme, label)
        if label == "bar":
            diff_bar(theme, label)
        if label == "kf":
            diff_keyframes(theme, label)
        if label == "typing":
            diff_typing(theme, label)
print("DIFF_DONE")
