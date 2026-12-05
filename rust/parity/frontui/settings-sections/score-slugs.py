#!/usr/bin/env python3
"""Scores every settings-slug capture in a directory with one metric set, so a port page and a reference
page are comparable line for line. Two node metrics are printed because the ledger's first table counted
`<` and the follow-up counted `<[a-z]`; printing both keeps a shape match from being an artefact of the
reader. rowCount comes from the probe's own log line and is what makes a fallback page with a different
number of people rows a stated caveat rather than a silent one.

usage: python3 score-slugs.py <dir> [prefix ...]
"""
import glob
import json
import os
import re
import sys

NOT_FOUND = "The page you're seeking is either gone or never was"


def collapsed(text):
    return re.sub(r"\s+", " ", text or "").strip()


def row_count(log_path):
    if not os.path.exists(log_path):
        return "?"
    for line in open(log_path, encoding="utf-8", errors="replace"):
        if line.startswith("debug "):
            try:
                return str(json.loads(line[6:]).get("rowCount"))
            except Exception:
                return "?"
    return "?"


def main():
    base = sys.argv[1]
    prefixes = sys.argv[2:] or ["ref-", "port-"]
    print(f"{'capture':34} {'href':30} {'nodes<':>7} {'nodestag':>9} {'text':>6} "
          f"{'rowCount':>8} {'notfound':>8} {'h12':>4}  heads")
    for prefix in prefixes:
        for path in sorted(glob.glob(os.path.join(base, prefix + "settings-*.json"))):
            d = json.load(open(path, encoding="utf-8"))
            html = d.get("html") or ""
            text = collapsed(d.get("text") or "")
            heads = re.findall(r">\s*([A-Z][A-Za-z ]{2,28})\s*</h[123]>", html)
            href = str(d.get("href") or "")
            href = re.sub(r"^https?://", "", href)
            name = os.path.basename(path)[:-5]
            print(f"{name:34} {href[:30]:30} {html.count('<'):7} "
                  f"{len(re.findall(r'<[a-z]', html)):9} {len(text):6} "
                  f"{row_count(path[:-5] + '.log'):>8} {str(NOT_FOUND in text):>8} {len(heads):4}  "
                  f"{heads[:6]}")
            print(f"{'':34} first140={text[:140]!r}")


main()
