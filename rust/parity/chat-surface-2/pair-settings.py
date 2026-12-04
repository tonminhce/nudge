#!/usr/bin/env python3
"""Pair the six AI-settings screens, which the plain differ cannot scope.

compare-chat-dom.py roots both halves at div[data-page-surface="main"]. The reference's settings pages
carry that marker (div.s1fsgade at [220, 0, 1220, 900]); the port's do not carry any data-page-surface
at all — that absence is row #201-e — so this wrapper falls back to the page's <main> element and stamps
the substitution into every report. The fallback is not symmetrical by construction, so these legs are a
content comparison, not an attribute comparison: a node-count/tag delta here may be #201-e itself.

Run:  python3 rust/parity/chat-surface-2/pair-settings.py
Read: SETTINGS_PAIR_<surface>_<theme>_RC= / SETTINGS_PIX_<surface>_<theme>_RC= / SETTINGS_PAIRS_DONE
"""
import importlib.util
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
WORKTREE = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
CMP_PATH = os.path.join(WORKTREE, "rust", "parity", "chat", "compare-chat-dom.py")
PIX = os.path.join(WORKTREE, "rust", "tools", "compare-objects-plane-pixels.py")
OUT = os.environ.get("OUT", "/tmp/cs2-pairs-settings")
THEMES = os.environ.get("THEMES", "light dark").split()
SCREENS = ["mcp", "models", "overview", "skills", "tools", "usage"]

spec = importlib.util.spec_from_file_location("compare_chat_dom", CMP_PATH)
cmp_mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cmp_mod)

original_subtree = cmp_mod.subtree


def scoped_subtree(nodes):
    root = next(
        (n for n in nodes if (n.get("attrs") or {}).get("data-page-surface") == "main"),
        None,
    )
    if root is None:
        root = next((n for n in nodes if n["tag"] == "main"), None)
    if root is None:
        raise SystemExit("capture has neither div[data-page-surface=main] nor a main element")
    kids = {}
    for node in nodes:
        kids.setdefault(node["parent"], []).append(node)
    ordered = []

    def walk(node):
        ordered.append(node)
        for child in kids.get(node["i"], []):
            walk(child)

    walk(root)
    return ordered


cmp_mod.subtree = scoped_subtree


def rooted(path):
    nodes = json.load(open(path))["nodes"]
    marker = any((n.get("attrs") or {}).get("data-page-surface") == "main" for n in nodes)
    root = next(n for n in nodes if marker and (n.get("attrs") or {}).get("data-page-surface") == "main") \
        if marker else next(n for n in nodes if n["tag"] == "main")
    return {"marker": marker, "tag": root["tag"], "cls": (root.get("cls") or "").split()[0:1],
            "rect": root["rect"]}


def main():
    os.makedirs(OUT, exist_ok=True)
    legs = 0
    for screen in SCREENS:
        slug = f"settings_ai_{screen}"
        for theme in THEMES:
            ref = f"/tmp/cs2-ref-{theme}-hash/_{slug}-{theme}-dom.json"
            prt = f"/tmp/cs2-port-{theme}-hash/_{slug}-{theme}-dom.json"
            if not (os.path.exists(ref) and os.path.exists(prt)):
                print(f"SETTINGS_PAIR_{screen}_{theme}_SKIPPED=1")
                continue
            report = cmp_mod.compare(ref, prt)
            report["rootScope"] = {"reference": rooted(ref), "port": rooted(prt)}
            name = f"{screen}-{theme}"
            json.dump(report, open(os.path.join(OUT, f"{name}.json"), "w"), indent=1, sort_keys=True)
            open(os.path.join(OUT, f"{name}.txt"), "w").write(
                json.dumps({"delta_count": report.get("delta_count"), "by_kind": report.get("by_kind")}) + "\n")
            print(f"SETTINGS_PAIR_{screen}_{theme}_RC=0 delta={report.get('delta_count')} "
                  f"nodes={report.get('reference_nodes')}/{report.get('port_nodes')} "
                  f"byKind={json.dumps(report.get('by_kind'), sort_keys=True)}")
            legs += 1
            rp = f"/tmp/cs2-ref-{theme}-hash/_{slug}-{theme}.png"
            pp = f"/tmp/cs2-port-{theme}-hash/_{slug}-{theme}.png"
            if os.path.exists(rp) and os.path.exists(pp):
                rc = subprocess.run(
                    ["python3", PIX, rp, pp, "--diff", os.path.join(OUT, f"{name}-diff.png")],
                    stdout=open(os.path.join(OUT, f"{name}-pixel.json"), "w"),
                    stderr=subprocess.STDOUT, check=False).returncode
                print(f"SETTINGS_PIX_{screen}_{theme}_RC={rc}")
    print(f"SETTINGS_PAIR_LEGS={legs}")
    print("SETTINGS_PAIRS_DONE")


main()
