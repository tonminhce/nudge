#!/usr/bin/env python3
"""Rect + style digest for the chat-surface DOM pair.

The tracked projections (project-dom.py) keep tag/class/role/text but not geometry, so the
two-sided container comparison in NOTES section 9 needs a small file that does carry rects.
This reads a raw capture-ai-ref.mjs dump and emits, for every node whose class matches the
chat/layout container names (or is a heading, button, input, progressbar), its tag, class,
rect, and the style subset the pair compares.

Usage: python3 geometry.py <raw-dump.json> <out.json> [extra class prefix]
"""

import json
import sys

CONTAINERS = [
    "chat-surface", "chat-frame", "chat-column", "chat-header-band", "chat-header",
    "chat-title-cell", "chat-title", "chat-thread-title", "chat-thread-title-anchor",
    "chat-thread-title-text", "chat-actions", "chat-actions-stack", "chat-actions-tabs",
    "chat-actions-portal", "chat-avatar", "chat-avatar-body", "chat-avatar-face",
    "chat-avatar-anim", "chat-content", "chat-content-inner", "chat-scroll",
    "chat-spacer-top", "chat-spacer-bottom", "chat-input-area", "chat-prompts",
    "chat-prompt-list", "chat-prompt-stack", "chat-prompt-button", "chat-greeting",
    "chat-banner", "chat-banner-content", "chat-banner-icon", "chat-banner-text",
    "chat-banner-label", "chat-composer", "chat-composer-editor", "chat-composer-slot",
    "chat-composer-actions", "chat-composer-actions-left", "chat-composer-actions-right",
    "chat-icon-button", "chat-tier-bars", "chat-tier-bar", "chat-ring", "chat-ring-track",
    "chat-ring-sr", "chat-file-input", "chat-thread-body", "chat-thread-record",
    "chat-side-panel-slot", "chat-header", "header-logo", "s1kdkk32", "sqdj8yx",
    "soyfdzc", "sgg9rh2", "syk0zjy", "s1av20bc", "s9pz9l0", "sgro0yi",
]

STYLE = [
    "color", "backgroundColor", "borderRadius", "fontSize", "fontWeight", "lineHeight",
    "minHeight", "display", "gap", "padding", "transition", "animation", "cursor", "opacity",
    "boxShadow", "outlineColor", "outlineWidth", "outlineStyle", "width", "height",
]


def main():
    src, out = sys.argv[1], sys.argv[2]
    extra = sys.argv[3:]
    with open(src) as handle:
        doc = json.load(handle)
    nodes = doc["nodes"] if isinstance(doc, dict) else doc
    rows = []
    for n in nodes:
        cls = (n.get("cls") or "").split()
        tag = (n.get("tag") or "").lower()
        attrs = n.get("attrs") or {}
        named = any(any(c == p or c.startswith(p) for p in CONTAINERS + extra) for c in cls)
        widget = tag in ("h1", "h2", "h3", "button", "input", "textarea", "aside", "svg")
        marked = attrs.get("role") in ("progressbar", "textbox", "dialog", "separator") or attrs.get("aria-label")
        if not (named or widget or marked):
            continue
        style = {k: v for k, v in (n.get("style") or {}).items() if k in STYLE}
        rows.append({
            "i": n.get("i"),
            "depth": n.get("depth"),
            "tag": tag,
            "cls": " ".join(cls)[:70],
            "ariaLabel": attrs.get("aria-label"),
            "role": attrs.get("role"),
            "href": attrs.get("href"),
            "data": {k: v for k, v in attrs.items() if k.startswith("data-") or k.startswith("aria-val")},
            "text": (n.get("text") or "").strip()[:40],
            "rect": [round(v, 2) for v in (n.get("rect") or [])],
            "vis": n.get("vis"),
            "style": style,
        })
    with open(out, "w") as handle:
        json.dump({"source": src.split("/")[-1], "url": doc.get("url") if isinstance(doc, dict) else None,
                   "nodeCount": doc.get("nodeCount") if isinstance(doc, dict) else len(nodes),
                   "rows": rows}, handle, indent=1, sort_keys=True)
    print("geometry rows", len(rows), "->", out)


main()
