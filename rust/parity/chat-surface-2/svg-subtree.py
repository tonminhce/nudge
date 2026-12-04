import json
import sys

LABELS = ("Collapse sidebar", "Home", "Settings", "Search")


def subtree(nodes, start):
    out = [start]
    i = nodes.index(start)
    base = start["depth"]
    for n in nodes[i + 1:]:
        if n["depth"] <= base:
            break
        out.append(n)
    return out


def show(label):
    for side in ("ref", "port"):
        path = "/tmp/cs2-%s-light-named/_chat-light-dom.json" % side
        try:
            d = json.load(open(path))
        except Exception as exc:
            print(side, "unreadable", exc)
            continue
        hits = [n for n in d["nodes"] if (n.get("attrs") or {}).get("aria-label") == label]
        print("== %s %s hits=%d" % (side, label, len(hits)))
        for h in hits[:1]:
            for n in subtree(d["nodes"], h):
                ind = "  " * (n["depth"] - h["depth"])
                a = n.get("attrs") or {}
                keep = {k: v for k, v in a.items()
                        if k in ("width", "height", "viewBox", "fill", "stroke", "d", "opacity")}
                print("   %s%s %s %s" % (ind, n["tag"], json.dumps(keep)[:150], n.get("cls", "")[:30]))


for lab in sys.argv[1:]:
    show(lab)
