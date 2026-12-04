#!/usr/bin/env python3
"""Two-sided icon census for the chat-surface DOM pair.

Reads the raw `named` projections of both halves (`/tmp/cs2-<side>-<theme>-named/
_chat-named-<theme>.json`) and prints, per named control, the computed colour the icon
inherits plus the shape list the instrument collected (`pathFills` = the svg's
path/circle/rect/g children, capped at 6 by the instrument).

Usage: python3 icon-census.py [light|dark]
"""
import json
import sys

NAMED = "/tmp/cs2-%s-%s-named/_chat-named-%s.json"
ORDER = [
    "composer-add", "composer-dictation", "composer-context", "composer-tier",
    "composer-send", "composer-editor", "greeting-h2", "provider-banner",
    "chip-workflow", "chip-record", "chip-what-i-can-do", "new-chat",
    "header-home", "header-close", "header-command-menu", "nav-search",
    "nav-collapse", "nav-home", "nav-settings",
]


def load(side, theme):
    path = NAMED % (side, theme, theme)
    try:
        rows = json.load(open(path))
    except Exception as exc:
        print("unreadable %s: %s" % (path, exc))
        return {}
    return {r.get("name"): r for r in rows}


def shape_sig(snap):
    if not snap:
        return "-"
    shapes = snap.get("pathFills") or []
    parts = []
    for s in shapes:
        fill = "F" if (s.get("fill") or "none") != "none" else "-"
        stroke = "S" if (s.get("stroke") or "none") != "none" else "-"
        parts.append("%s%s%s%s" % (s.get("tag", "?")[0], fill, stroke, s.get("opacity", "?")))
    return ",".join(parts) if parts else "no-shapes"


def colour(snap):
    if not snap:
        return "-"
    return (snap.get("iconColor") or "-").replace("color(display-p3 ", "p3 ").replace(")", "")


def main():
    theme = sys.argv[1] if len(sys.argv) > 1 else "light"
    ref = load("ref", theme)
    port = load("port", theme)
    agree = 0
    checked = 0
    print("control                  found(ref/port)  colour ref -> port                 shapes ref -> port")
    for name in ORDER:
        r, p = ref.get(name), port.get(name)
        rs = (r or {}).get("states", {}).get("idle") if (r or {}).get("found") else None
        ps = (p or {}).get("states", {}).get("idle") if (p or {}).get("found") else None
        if not rs or not ps:
            print("%-24s %s/%s" % (name, bool(r and r.get("found")), bool(p and p.get("found"))))
            continue
        checked += 1
        same = (rs.get("iconColor") == ps.get("iconColor")
                and rs.get("iconFill") == ps.get("iconFill")
                and rs.get("iconStroke") == ps.get("iconStroke")
                and len(rs.get("pathFills") or []) == len(ps.get("pathFills") or []))
        agree += 1 if same else 0
        print("%-24s yes/yes %-30s %-14s -> %-14s %s%s" % (
            name,
            "%s|%s|%s" % (colour(rs), (rs.get("iconFill") or "-"), (rs.get("iconStroke") or "-")[:14]),
            shape_sig(rs), shape_sig(ps),
            "" if same else "DIFF",
            "" if rs.get("iconColor") == ps.get("iconColor") else " colour",
        ))
    print("AGREE %d of %d comparable controls (theme=%s)" % (agree, checked, theme))


main()
