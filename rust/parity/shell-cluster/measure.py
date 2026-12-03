#!/usr/bin/env python3
"""Print the workspace-shell cluster metrics from the before/ and after/ captures.

usage: python3 rust/parity/shell-cluster/measure.py
"""

import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))


def dom(base, group, side, route):
    path = os.path.join(HERE, base, group, f"{side}-{route}-dom.json")
    with open(path) as handle:
        return json.load(handle)["structure"]


def box(node):
    b = node["box"]
    return f"({b['x']:g},{b['y']:g},{b['width']:g},{b['height']:g})"


def named(nodes, class_token=None, text=None, tag=None, visible_only=True):
    out = []
    for node in nodes:
        if visible_only and not node["visible"]:
            continue
        if class_token and class_token not in " ".join(node["classes"]):
            continue
        if tag and node["tag"] != tag:
            continue
        if text is not None and node["text"].strip() != text:
            continue
        out.append(node)
    return out


def first(nodes, *args, **kwargs):
    hits = named(nodes, *args, **kwargs)
    return box(hits[0]) if hits else "absent"


def imgs(nodes):
    return [
        (node["attrs"].get("src", "").split("/images/")[-1], box(node))
        for node in named(nodes, tag="img")
        if "404" in node["attrs"].get("src", "")
    ]


def band_title(nodes, text):
    hits = [n for n in named(nodes, text=text) if n["box"]["x"] >= 225]
    return box(min(hits, key=lambda n: n["box"]["y"])) if hits else "absent"


def controls(nodes):
    out = {}
    for node in named(nodes):
        label = node["text"].strip()
        if label in ("Filter", "Sort", "Options") and node["box"]["width"] > 0:
            out.setdefault(label, box(node))
    return out


def toast(nodes):
    for node in nodes:
        if "t-toast-viewport" in node["classes"]:
            return "t-toast-viewport " + box(node)
    for node in nodes:
        b = node["box"]
        if b["x"] == 1428 and b["y"] == 888:
            return f"role={node.get('role')} class={node['classes'][:1]} {box(node)}"
    return "absent"


def overlap(nodes):
    logo = [n for n in nodes if "header-logo" in n["classes"]]
    title = [n for n in nodes if n["classes"][:1] == ["record-title"]]
    if not logo or not title:
        return "logo/title overlap=0 (no header-logo node)"
    a, b = logo[0]["box"], title[0]["box"]
    width = max(0.0, min(a["x"] + a["width"], b["x"] + b["width"]) - max(a["x"], b["x"]))
    height = max(0.0, min(a["y"] + a["height"], b["y"] + b["height"]) - max(a["y"], b["y"]))
    return (
        f"header-logo={box(logo[0])} record-title={box(title[0])} "
        f"overlap={width * height:.1f}px2"
    )


def rail_brand(nodes):
    hits = [
        n
        for n in nodes
        if abs(n["box"]["x"] - 8) < 1 and abs(n["box"]["y"] - 9.5) < 1 and n["box"]["height"] == 28
    ]
    if not hits:
        return "rail brand row absent"
    node = min(hits, key=lambda n: n["depth"])
    label = node["classes"][0] if node["classes"] else node["tag"]
    return f"{label} {box(node)}"


def report(base):
    print(f"--- {base} ---")
    ref = dom("after", "notfound", "reference", "notfound")
    port = dom(base, "notfound", "nudge", "notfound")
    print(f"row1 404 images   ref={imgs(ref)}")
    print(f"row1 404 images   port={imgs(port)}")
    print(f"     overlay/card ref={first(ref, 'ss25bak')} port_overlay={first(port, 'not-found-overlay')}")
    for group, route, text in [
        ("band", "workflows", "Workflows"),
        ("band", "agents", "Agents"),
        ("wordmark", "people", "People"),
    ]:
        ref = dom("after", group, "reference", route)
        port = dom(base, group, "nudge", route)
        hidden = [n for n in port if "app-header" in n["classes"]]
        vis = "visible" if hidden and hidden[0]["visible"] else "hidden"
        print(
            f"{group}/{route}: app-header={vis} ref_band_title={band_title(ref, text)} "
            f"port_band_title={band_title(port, text)}"
        )
    ref = dom("after", "wordmark", "reference", "people")
    port = dom(base, "wordmark", "nudge", "people")
    print(f"     ref {overlap(ref)}")
    print(f"     ref rail-brand row {rail_brand(ref)}")
    print(f"     port {overlap(port)}")
    print(f"     port rail-brand row {rail_brand(port)}")
    print(f"     ref index controls {controls(ref)}")
    print(f"     port index controls {controls(port)}")
    print(f"     ref toast {toast(ref)}")
    print(f"     port toast {toast(port)}")


if __name__ == "__main__":
    report("before")
    report("after")
