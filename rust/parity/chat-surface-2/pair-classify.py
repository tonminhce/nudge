#!/usr/bin/env python3
"""Bucket the deltas in each pair artifact so the residual count per surface separates the
systematic 1px main-area inset and animation-phase rect noise from structural differences.

compare-chat-dom.py indexes nodes by pre-order position inside div[data-page-surface="main"],
so a delta index resolves to the exact node on both sides (clamped to the shorter subtree).
Prints CLASSIFY_LEGS=/SHELL_INSET=/ANIM_PHASE=/OFFSCREEN=/STRUCTURAL= and one line per leg.
"""
import glob
import json
import os
import sys

PAIRS = os.environ.get("PAIRS", "/tmp/cs2-pairs")
CAP_ROOT = os.environ.get("CAP_ROOT", "/tmp")
UUID = "00000000_0000_4000_8000_000000000000"

# capture slug -> (reference label, port label); the labels are the pair-diff.sh arguments.
LEGS = [
    ("chat", "chat", "core", "core"),
    ("chat-thread", f"chat_{UUID}", "core", "core"),
    ("inbox", "inbox", "core", "core"),
    ("agents", "agents", "core", "core"),
    ("chat-typing", "chat", "typing", "typing"),
    ("chat-thread-typing", f"chat_{UUID}", "typing", "typing"),
    ("chat-menu", "chat", "menu", "menu"),
]


def subtree(path):
    doc = json.load(open(path))
    nodes = doc["nodes"]
    kids = {}
    for n in nodes:
        kids.setdefault(n.get("parent"), []).append(n["i"])
    by = {n["i"]: n for n in nodes}
    root = next(n for n in nodes if (n.get("attrs") or {}).get("data-page-surface") == "main")
    order = []
    stack = [root["i"]]
    while stack:
        i = stack.pop(0)
        order.append(by[i])
        stack = kids.get(i, []) + stack
    return order


def classify(delta, ref_node, port_node):
    kind = delta.get("kind")
    rect = delta.get("reference_value")
    port_rect = delta.get("port_value")
    if kind == "node-count":
        return "structural"
    if kind == "geometry" and rect == [220, 0, 1220, 900] and port_rect == [221, 0, 1219, 900]:
        return "shell-inset"
    if kind == "style" and delta.get("property") == "width" and rect == "1220px" and port_rect == "1219px":
        return "shell-inset"
    if kind == "geometry" and rect[3] > 0 and abs(rect[0] - port_rect[0]) == 3.2 and rect[2] == port_rect[2]:
        return "anim-phase"
    if kind == "geometry" and (rect[3] == 0 or rect[1] <= -9000 or port_rect[3] == 0 or port_rect[1] <= -9000):
        return "offscreen"
    cls = (ref_node.get("cls") or "") + " " + (port_node.get("cls") or "")
    if "_eye_" in cls or "_root_15z29" in cls:
        return "anim-phase"
    return "structural"


rows = []
totals = {"shell-inset": 0, "anim-phase": 0, "offscreen": 0, "structural": 0, "total": 0}
for surface, slug, ref_label, port_label in LEGS:
    for theme in ("light", "dark"):
        pair = os.path.join(PAIRS, f"{surface}-{theme}.json")
        if not os.path.exists(pair):
            print(f"SKIP {surface} {theme}: no {pair}", file=sys.stderr)
            continue
        ref = subtree(f"{CAP_ROOT}/cs2-ref-{theme}-{ref_label}/_{slug}-{theme}-dom.json")
        prt = subtree(f"{CAP_ROOT}/cs2-port-{theme}-{port_label}/_{slug}-{theme}-dom.json")
        doc = json.load(open(pair))
        buckets = {"shell-inset": 0, "anim-phase": 0, "offscreen": 0, "structural": 0}
        top = {}
        for d in doc.get("deltas", []):
            i = min(d.get("index", 0), len(ref) - 1, len(prt) - 1)
            b = classify(d, ref[i], prt[i])
            buckets[b] += 1
            if b == "structural":
                key = f'{d.get("kind")}/{d.get("property") or d.get("reference") or ""}:{ref[i]["tag"]}.{(ref[i].get("cls") or "").split()[0] if ref[i].get("cls") else "-"}'
                top[key] = top.get(key, 0) + 1
        for k, v in buckets.items():
            totals[k] += v
        totals["total"] += sum(buckets.values())
        rows.append({"surface": surface, "theme": theme, **buckets, "total": sum(buckets.values()),
                     "structuralTop": dict(sorted(top.items(), key=lambda kv: -kv[1])[:8])})
        print(f"{surface:<20} {theme:<6} total={rows[-1]['total']:<4} inset={buckets['shell-inset']:<2} "
              f"phase={buckets['anim-phase']} off={buckets['offscreen']} structural={buckets['structural']}")

out = os.path.join(PAIRS, "classification.json")
json.dump({"totals": totals, "legs": rows}, open(out, "w"), indent=1, sort_keys=True)
print(f"CLASSIFY_LEGS={len(rows)}")
print(f"SHELL_INSET={totals['shell-inset']} ANIM_PHASE={totals['anim-phase']} "
      f"OFFSCREEN={totals['offscreen']} STRUCTURAL={totals['structural']} TOTAL={totals['total']}")
print("WROTE", out)
