import json
import re
import sys

SIDES = ("ref", "port")


def nodes(side, theme):
    d = json.load(open("/tmp/cs2-%s-%s-core/_chat-%s-dom.json" % (side, theme, theme)))
    return d["nodes"]


def status(ns, i, node):
    if (node.get("attrs") or {}).get("aria-hidden") == "true":
        return "self"
    depth = node["depth"]
    j = i - 1
    while j >= 0:
        m = ns[j]
        if m["depth"] < depth:
            if (m.get("attrs") or {}).get("aria-hidden") == "true":
                return "wrap"
            depth = m["depth"]
        j -= 1
        if m["depth"] < depth:
            depth = m["depth"]
    return "visible"


def label(ns, i, node):
    depth = node["depth"]
    j = i - 1
    while j >= 0:
        m = ns[j]
        if m["depth"] < depth:
            a = m.get("attrs") or {}
            lab = a.get("aria-label") or a.get("title")
            if lab:
                return "%s[%s]" % (m["tag"], lab.strip()[:34])
            depth = m["depth"]
        j -= 1
    return ""


def collect(side, theme):
    ns = nodes(side, theme)
    out = {}
    for i, n in enumerate(ns):
        if n["tag"] != "svg":
            continue
        name = (n.get("cls") or "").replace("tabler-icon ", "").strip() or "no-class"
        lab = label(ns, i, n) or "(unlabelled @%s)" % (n.get("rect"),)
        key = lab
        prev = out.get(key)
        rec = {"icon": name, "state": status(ns, i, n), "rect": n.get("rect")}
        if prev and prev["icon"] == name:
            continue
        if prev and prev["state"] == "visible":
            continue
        out[key] = rec
    return out


theme = sys.argv[1] if len(sys.argv) > 1 else "light"
r = collect("ref", theme)
p = collect("port", theme)
keys = sorted(set(r) | set(p))
print("label                              reference                              port")
for k in keys:
    a = r.get(k)
    b = p.get(k)
    fa = "%s/%s" % (a["icon"], a["state"]) if a else "-"
    fb = "%s/%s" % (b["icon"], b["state"]) if b else "-"
    flag = ""
    if a and b and (a["icon"] != b["icon"] or a["state"] != b["state"]):
        flag = "  <-- DIFF"
    print("%-34s %-36s %-30s%s" % (k[:34], fa, fb, flag))
