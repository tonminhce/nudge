#!/usr/bin/env python3
"""Scores pair-port.json against pair-reference.json.

Two things this must not do:
  * compare caret colours as raw strings - the reference serialises `color(display-p3 .922 .922 .922)` where
    the port writes `0.922`, and the two surfaces may be in different colour schemes, so a raw comparison
    reports a difference that is only formatting or theme. Instead each measured caret is resolved to the
    NAME of the :root token whose value it equals, and the token names are what get compared.
  * invent a reference value from a missing artifact - a side with no file prints NO_ARTIFACT.

Usage: python3 score-pair.py <dir>
"""
import json
import os
import re
import sys

NUM = re.compile(r"[-+]?\d*\.?\d+(?:[eE][-+]?\d+)?")


def numbers(value):
    return tuple(round(float(part), 3) for part in NUM.findall(value or ""))


def token_name(caret, tokens):
    """Which --t-font-color-* token does this computed colour come from?"""
    target = numbers(caret)
    if not target:
        return "unknown"
    for name, declared in tokens.items():
        if numbers(declared) == target:
            return name.replace("--t-font-color-", "")
    if target in {numbers("rgb(0, 0, 0)"), numbers("rgb(255, 255, 255)")}:
        return {"(0.0, 0.0, 0.0)": "black", "(1.0, 1.0, 1.0)": "white"}.get(str(target), "other")
    return f"other{target}"


def scheme_of(tokens):
    primary = numbers(tokens.get("--t-font-color-primary", ""))
    if not primary:
        return "?"
    return "dark" if primary and primary[0] > 0.5 else "light"


def load(directory, side):
    path = os.path.join(directory, f"pair-{side}.json")
    if not os.path.exists(path):
        return None
    return json.load(open(path))


def main():
    directory = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    port = load(directory, "port")
    ref = load(directory, "reference")
    if not port or not ref:
        print("NO_ARTIFACT=port" if not port else "", "NO_ARTIFACT=reference" if not ref else "")
        sys.exit(3)

    print("=== CC-7 caret, resolved to the token each surface uses (label-keyed, not index-keyed) ===")
    for page in sorted(set(port["pages"]) & set(ref["pages"])):
        p = port["pages"][page].get("caret") or {}
        r = ref["pages"][page].get("caret") or {}
        print(f"--- {page} (port scheme={scheme_of(p.get('tokens', {}))}, reference scheme={scheme_of(r.get('tokens', {}))})")
        p_inputs = {(i["label"], i["type"]): i for i in p.get("inputs", [])}
        r_inputs = {(i["label"], i["type"]): i for i in r.get("inputs", [])}
        keys = sorted(set(p_inputs) | set(r_inputs), key=str)
        if not keys:
            print("  (no text-like inputs on either side)")
        for name in sorted(set(list(p.get("tokens", {})) + list(r.get("tokens", {})))):
            print(f"    token {name:32} port={p.get('tokens', {}).get(name, '-'):26} reference={r.get('tokens', {}).get(name, '-')}")
        for key in keys:
            pi, ri = p_inputs.get(key), r_inputs.get(key)
            if pi and ri:
                pt = token_name(pi["caretColor"], p.get("tokens", {}))
                rt = token_name(ri["caretColor"], r.get("tokens", {}))
                verdict = "SAME TOKEN" if pt == rt else "DIFFERS"
                print(f"  {str(key):34} port={pt:10}({pi['caretColor']}) ref={rt:10}({ri['caretColor']}) {verdict}")
            else:
                which = "port only" if pi else "reference only"
                print(f"  {str(key):34} present on the {which} only")

    print()
    print("=== CC-5 the record click, same selector on both sides ===")
    for selector in sorted(set((port["pages"].get("/objects/people", {}).get("clicks") or {}))):
        pc = (port["pages"]["/objects/people"].get("clicks") or {}).get(selector, {})
        rc = (ref["pages"]["/objects/people"].get("clicks") or {}).get(selector, {})

        def shape(record):
            after = record.get("urlAfter")
            if not after:
                return "no target", "-", "-"
            changed = after != record.get("urlBefore")
            if "panel=" in after:
                kind = "PANEL (url query)"
            elif changed:
                kind = "NAVIGATED to a record page"
            else:
                kind = "nothing changed"
            return kind, after.split("/", 3)[-1], record.get("tableStillMounted")

        pk, pa, pr_ = shape(pc)
        rk, ra, rr = shape(rc)
        print(f"  selector {selector}")
        print(f"    port      {pk:32} rows_after={pr_} url=.../{pa}")
        print(f"    reference {rk:32} rows_after={rr} url=.../{ra}")
        print(f"    verdict   {'SAME' if pk == rk else 'DIFFERS'}")
        if pc.get("result") or rc.get("result"):
            pdialog = (pc.get("result") or {}).get("dialogs")
            rdialog = (rc.get("result") or {}).get("dialogs")
            print(f"    [role=dialog] seen after click: port={pdialog} reference={rdialog}"
                  "  (the reference mounts hashed classes, so 0 there means the selector cannot see it, not absence)")
        pmatch = re.search(r"panel=([^&]+)", pc.get("urlAfter") or "")
        rmatch = re.search(r"panel=([^&]+)", rc.get("urlAfter") or "")
        if pmatch and rmatch:
            print(f"    panel value port={pmatch.group(1)} reference={rmatch.group(1)}"
                  f" -> {'SAME' if pmatch.group(1) == rmatch.group(1) else 'DIFFERS'}")

    print()
    print("=== CC-6 create affordances, from each surface's own control list ===")
    for side, data in (("port", port), ("reference", ref)):
        buttons = ((data["pages"].get("/objects/people") or {}).get("buttons") or {}).get("buttons", [])
        hits = [b for b in buttons if re.search(r"\b(create|add|new)\b", (b["text"] + " " + b["cls"]), re.I)]
        print(f"  {side}: {len(buttons)} visible controls, {len(hits)} create/add/new shaped:")
        for b in hits:
            print(f"    <{b['tag']}> text='{b['text']}' cls='{b['cls']}' testid={b['testid']} y={b['y']}")


if __name__ == "__main__":
    main()
